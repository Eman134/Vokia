use std::path::Path;
use std::process::Output;
use std::time::{Duration, Instant};

use tauri::AppHandle;
use tokio::time::timeout;

use crate::claude::{ask as claude_ask, classify_provider_error, ClaudeError};
use crate::i18n::{self, locale_from_app, Locale};
use crate::providers::{ProviderConfig, ProviderProtocol};

use super::args::TestProviderConfigArgs;
use super::catalog::validate_provider_config;
use super::model::TestProviderResult;
use super::process::{resolve_program, timeout_message, BoundedRun};

const TEST_TIMEOUT_SECS: u64 = 20;
const OTHER_ERROR: &str = "other";
const LIMIT_ERROR: &str = "limit";
const MODEL_UNAVAILABLE_ERROR: &str = "model-unavailable";

pub(crate) async fn test_provider_config_exec(
    app: &AppHandle,
    args: TestProviderConfigArgs,
) -> Result<TestProviderResult, String> {
    let locale = locale_from_app(app);
    let TestProviderConfigArgs { config, model } = args;
    validate_provider_config(locale, &config)?;
    let (program_path, base_args) = match resolve_program(locale, &config.default_command) {
        Ok(resolved) => resolved,
        Err(message) => return Ok(TestProviderResult::failed(0, OTHER_ERROR, message)),
    };
    let model = model
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
        .unwrap_or(&config.default_model)
        .to_string();
    let probe = ProviderProbe {
        locale,
        config: &config,
        program_path: &program_path,
        base_args: &base_args,
        model: &model,
        prompt: i18n::text(locale, "providers.testPingPrompt"),
    };
    let started = Instant::now();
    let result = probe.run().await;
    let latency_ms = started.elapsed().as_millis() as u64;
    Ok(match result {
        Ok(reply) => TestProviderResult::passed(latency_ms, reply),
        Err(err) => {
            let (kind, message) = classify_test_error(locale, &err, &config, &model);
            TestProviderResult::failed(latency_ms, kind, message)
        }
    })
}

// Um pedido mínimo ao provedor, pelo mesmo caminho que uma conversa real usaria.
struct ProviderProbe<'a> {
    locale: Locale,
    config: &'a ProviderConfig,
    program_path: &'a Path,
    base_args: &'a [String],
    model: &'a str,
    prompt: &'a str,
}

impl ProviderProbe<'_> {
    async fn run(&self) -> Result<String, ClaudeError> {
        let limit = Duration::from_secs(TEST_TIMEOUT_SECS);
        if let Some(result) = crate::orchestrator::test_persistent_provider(
            self.config,
            self.program_path,
            self.base_args,
            self.model,
            limit,
        )
        .await
        {
            return result;
        }
        match self.config.protocol {
            ProviderProtocol::ClaudeLive => timeout(limit, claude_ask(self.program_path, self.prompt, "", self.model))
                .await
                .map_err(|_| ClaudeError::Timeout(limit))
                .and_then(|inner| inner)
                .map(|reply| reply.text),
            _ => self.run_cli(limit).await,
        }
    }

    async fn run_cli(&self, limit: Duration) -> Result<String, ClaudeError> {
        let args = build_test_args(self.config, self.base_args, self.model, self.prompt);
        let stdin_prompt = match (&self.config.protocol, &self.config.generic) {
            (ProviderProtocol::GenericCli, Some(spec)) if spec.prompt_via_stdin => Some(self.prompt),
            _ => None,
        };
        let output = BoundedRun::new(self.locale, limit)
            .run_for_provider(&self.config.id, self.program_path, &args, stdin_prompt)
            .await
            .map_err(ClaudeError::Reported)?;
        self.interpret(output)
    }

    fn interpret(&self, out: Output) -> Result<String, ClaudeError> {
        let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
        let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
        let combined = if stderr.trim().is_empty() {
            stdout.clone()
        } else if stdout.trim().is_empty() {
            stderr
        } else {
            format!("{stdout}\n{stderr}")
        };
        if let Some(classified) = classify_provider_error(
            &self.config.id,
            self.model,
            &combined,
            &self.config.rate_limit_patterns,
            &self.config.model_unavailable_patterns,
        ) {
            return Err(classified);
        }
        if !out.status.success() {
            return Err(ClaudeError::Exit { code: out.status.code(), message: combined });
        }
        Ok(stdout.trim().to_string())
    }
}

fn build_test_args(
    config: &ProviderConfig,
    base_args: &[String],
    model: &str,
    prompt: &str,
) -> Vec<String> {
    let mut args = base_args.to_vec();
    match config.protocol {
        ProviderProtocol::CodexJsonl => {
            args.extend(["exec".to_string(), "--json".to_string()]);
            if !model.is_empty() {
                args.extend(["--model".to_string(), model.to_string()]);
            }
            args.push(prompt.to_string());
        }
        ProviderProtocol::OpenCodeJson => {
            args.extend([
                "run".to_string(),
                "--format".to_string(),
                "json".to_string(),
            ]);
            if !model.is_empty() {
                args.extend(["--model".to_string(), model.to_string()]);
            }
            args.push(prompt.to_string());
        }
        ProviderProtocol::AntigravityStream => {
            args.extend([
                "-p".to_string(),
                prompt.to_string(),
                "--output-format".to_string(),
                "stream-json".to_string(),
            ]);
            if !model.is_empty() {
                args.extend(["--model".to_string(), model.to_string()]);
            }
        }
        ProviderProtocol::GenericCli => {
            if let Some(spec) = &config.generic {
                if let Some(model_flag) = &spec.model_flag {
                    if !model.is_empty() {
                        args.extend([model_flag.clone(), model.to_string()]);
                    }
                }
                args.extend(spec.json_output_args.iter().cloned());
                for item in &spec.prompt_args {
                    args.push(item.replace("{prompt}", prompt));
                }
            } else {
                args.extend(["-p".to_string(), prompt.to_string()]);
            }
        }
        ProviderProtocol::ClaudeLive | ProviderProtocol::CodexAppServer | ProviderProtocol::Acp => {}
    }
    args
}

fn classify_test_error(
    locale: Locale,
    err: &ClaudeError,
    config: &ProviderConfig,
    model: &str,
) -> (&'static str, String) {
    match err {
        ClaudeError::ModelUnavailable { detail, .. } => (MODEL_UNAVAILABLE_ERROR, detail.clone()),
        ClaudeError::UsageLimit(_) | ClaudeError::LimitExhausted => {
            (LIMIT_ERROR, i18n::text(locale, "providers.usageLimitReached").to_string())
        }
        ClaudeError::Reported(message) | ClaudeError::Exit { message, .. } => {
            if let Some(classified) = classify_provider_error(
                &config.id,
                model,
                message,
                &config.rate_limit_patterns,
                &config.model_unavailable_patterns,
            ) {
                return classify_test_error(locale, &classified, config, model);
            }
            (OTHER_ERROR, message.clone())
        }
        ClaudeError::Timeout(duration) => (OTHER_ERROR, timeout_message(locale, *duration)),
        ClaudeError::Spawn(io_err) => (
            OTHER_ERROR,
            i18n::format(locale, "providers.cliRunFailed", &[("error", &io_err.to_string())]),
        ),
        other => (OTHER_ERROR, format!("{other:?}")),
    }
}
