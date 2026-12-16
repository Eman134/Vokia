use std::process::Stdio;
use std::sync::Arc;

use tokio::io::AsyncWriteExt;
use tokio::process::{Child, ChildStderr, ChildStdout};
use tokio::sync::Mutex as AsyncMutex;

use super::classify::{classify_auth_diagnostic_error, CATEGORY_OTHER};
use super::executable::resolve_provider_executable;
use super::model::{LoginSessionPhase, ProviderLoginState};
use super::sessions::LoginSessions;
use super::texts::{format, text};
use crate::claude::{base_command, kill_process_tree};
use crate::i18n::Locale;
use crate::provider_env::{apply_provider_env, ProviderEnvRegistry};
use crate::providers::{
    AuthFlowKind, ProviderAuthDiagnosticRules, ProviderAuthFlowSpec, ProviderConfig,
};

#[derive(Default)]
pub struct ProviderLoginManager {
    sessions: LoginSessions,
}

fn select_auth_flow<'a>(
    locale: Locale,
    config: &'a ProviderConfig,
    flow_id: Option<&str>,
) -> Result<&'a ProviderAuthFlowSpec, String> {
    if config.auth_flows.is_empty() {
        return Err(format(locale, "noFlows", &[("provider", &config.label)]));
    }
    let Some(wanted) = flow_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(&config.auth_flows[0]);
    };
    config
        .auth_flows
        .iter()
        .find(|flow| flow.id == wanted)
        .ok_or_else(|| {
            format(
                locale,
                "flowNotFound",
                &[("flow", wanted), ("provider", &config.label)],
            )
        })
}

fn initial_phase(kind: AuthFlowKind) -> (LoginSessionPhase, &'static str) {
    match kind {
        AuthFlowKind::DeviceCode => (LoginSessionPhase::AwaitingDeviceCode, "awaitDeviceCode"),
        AuthFlowKind::PasteCode => (LoginSessionPhase::AwaitingPasteCode, "awaitPasteCode"),
        _ => (LoginSessionPhase::AwaitingBrowser, "awaitBrowser"),
    }
}

impl ProviderLoginManager {
    pub fn get_state(&self, provider_id: &str) -> Option<ProviderLoginState> {
        self.sessions.state_of(provider_id)
    }

    pub async fn start_login(
        &self,
        locale: Locale,
        config: &ProviderConfig,
        flow_id: Option<&str>,
        api_key: Option<&str>,
        env_registry: &ProviderEnvRegistry,
    ) -> Result<ProviderLoginState, String> {
        let flow = select_auth_flow(locale, config, flow_id)?;
        // Cancela qualquer login anterior do mesmo provedor antes de iniciar outro.
        let _ = self.cancel_login(locale, &config.id);
        match flow.kind {
            AuthFlowKind::FreeNoLogin => {
                Ok(self.complete(config, flow, text(locale, "freeNoLogin")))
            }
            AuthFlowKind::ApiKey => self.save_api_key(locale, config, flow, api_key, env_registry),
            AuthFlowKind::Browser | AuthFlowKind::DeviceCode | AuthFlowKind::PasteCode => {
                self.spawn_cli_login(locale, config, flow, env_registry)
            }
        }
    }

    fn complete(
        &self,
        config: &ProviderConfig,
        flow: &ProviderAuthFlowSpec,
        message: String,
    ) -> ProviderLoginState {
        let state = ProviderLoginState::new(
            &config.id,
            &flow.id,
            flow.kind,
            LoginSessionPhase::Completed,
            message,
        );
        self.sessions.set(&config.id, state.clone(), None, None);
        state
    }

    fn save_api_key(
        &self,
        locale: Locale,
        config: &ProviderConfig,
        flow: &ProviderAuthFlowSpec,
        api_key: Option<&str>,
        env_registry: &ProviderEnvRegistry,
    ) -> Result<ProviderLoginState, String> {
        let env_key = flow
            .env_var
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .ok_or_else(|| {
                format(
                    locale,
                    "flowWithoutKeyVar",
                    &[("flow", &flow.id), ("provider", &config.label)],
                )
            })?;
        let key_value = api_key
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| format(locale, "enterKeyValue", &[("name", env_key)]))?;
        env_registry.set_var(locale, &config.id, env_key, key_value, true)?;
        Ok(self.complete(
            config,
            flow,
            format(locale, "keySaved", &[("name", env_key)]),
        ))
    }

    fn spawn_cli_login(
        &self,
        locale: Locale,
        config: &ProviderConfig,
        flow: &ProviderAuthFlowSpec,
        env_registry: &ProviderEnvRegistry,
    ) -> Result<ProviderLoginState, String> {
        let resolved = resolve_provider_executable(locale, &config.default_command)?;
        let mut args = resolved.base_args.clone();
        args.extend(flow.command_args.iter().cloned());
        let mut cmd = base_command(&resolved.program);
        apply_provider_env(&mut cmd, &env_registry.resolve_env_for_provider(&config.id));
        cmd.args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = cmd.spawn().map_err(|err| {
            format(
                locale,
                "loginSpawnFailed",
                &[("provider", &config.label), ("error", &err.to_string())],
            )
        })?;
        let pid = child.id();
        let stdin = child.stdin.take().map(|s| Arc::new(AsyncMutex::new(s)));
        let (stdout, stderr) = (child.stdout.take(), child.stderr.take());

        let (phase, message_key) = initial_phase(flow.kind);
        let initial_state = ProviderLoginState::new(
            &config.id,
            &flow.id,
            flow.kind,
            phase,
            text(locale, message_key),
        );
        self.sessions
            .set(&config.id, initial_state.clone(), pid, stdin);

        let watch = LoginWatch {
            sessions: self.sessions.clone(),
            provider_id: config.id.clone(),
            diag_rules: config.auth_diagnostics.clone(),
            locale,
        };
        tokio::spawn(watch.run(child, stdout, stderr));
        Ok(initial_state)
    }

    pub async fn submit_code(
        &self,
        locale: Locale,
        provider_id: &str,
        code: &str,
    ) -> Result<ProviderLoginState, String> {
        let trimmed = code.trim();
        if trimmed.is_empty() {
            return Err(text(locale, "codeRequired"));
        }
        let (stdin_handle, state) = self
            .sessions
            .with(|sessions| {
                sessions
                    .get(provider_id)
                    .map(|s| (s.stdin.clone(), s.state.clone()))
            })
            .ok_or_else(|| format(locale, "noActiveLogin", &[("provider", provider_id)]))?;
        let stdin_arc = stdin_handle.ok_or_else(|| text(locale, "stdinClosed"))?;
        // Envia código apenas pelo stdin da CLI, nunca para logs.
        let mut stdin = stdin_arc.lock().await;
        stdin
            .write_all(format!("{trimmed}\n").as_bytes())
            .await
            .map_err(|err| format(locale, "codeSendFailed", &[("error", &err.to_string())]))?;
        let _ = stdin.flush().await;
        Ok(state)
    }

    pub fn cancel_login(
        &self,
        locale: Locale,
        provider_id: &str,
    ) -> Result<ProviderLoginState, String> {
        self.sessions.with(|sessions| {
            let Some(session) = sessions.get_mut(provider_id) else {
                return Ok(ProviderLoginState::new(
                    provider_id,
                    "",
                    AuthFlowKind::Browser,
                    LoginSessionPhase::Cancelled,
                    text(locale, "noLoginRunning"),
                ));
            };
            if let Some(pid) = session.pid.take() {
                kill_process_tree(pid);
            }
            session.stdin = None;
            session.state.phase = LoginSessionPhase::Cancelled;
            session.state.message = Some(text(locale, "loginCancelled"));
            Ok(session.state.clone())
        })
    }
}

// Acompanha o processo de login até o fim e grava o resultado na sessão, a menos que tenha sido cancelada.
struct LoginWatch {
    sessions: LoginSessions,
    provider_id: String,
    diag_rules: Option<ProviderAuthDiagnosticRules>,
    locale: Locale,
}

impl LoginWatch {
    async fn run(self, mut child: Child, stdout: Option<ChildStdout>, stderr: Option<ChildStderr>) {
        let collected = Arc::new(AsyncMutex::new(String::new()));
        let stdout_task = stdout.map(|s| {
            tokio::spawn(self.sessions.clone().pump_lines(
                s,
                self.provider_id.clone(),
                Arc::clone(&collected),
            ))
        });
        let stderr_task = stderr.map(|s| {
            tokio::spawn(self.sessions.clone().pump_lines(
                s,
                self.provider_id.clone(),
                Arc::clone(&collected),
            ))
        });
        let status = child.wait().await;
        for task in [stdout_task, stderr_task].into_iter().flatten() {
            let _ = task.await;
        }
        let combined = collected.lock().await.clone();
        self.finish(status, &combined);
    }

    fn finish(&self, status: std::io::Result<std::process::ExitStatus>, output: &str) {
        let locale = self.locale;
        self.sessions.with(|sessions| {
            let Some(session) = sessions.get_mut(&self.provider_id) else {
                return;
            };
            session.pid = None;
            session.stdin = None;
            if session.state.phase == LoginSessionPhase::Cancelled {
                return;
            }
            match status {
                Ok(exit) if exit.success() => {
                    session.state.phase = LoginSessionPhase::Completed;
                    session.state.message = Some(text(locale, "loginDone"));
                    session.state.error_category = None;
                }
                Ok(exit) => {
                    let classified =
                        classify_auth_diagnostic_error(locale, output, self.diag_rules.as_ref());
                    session.state.phase = LoginSessionPhase::Error;
                    session.state.error_category = Some(classified.category);
                    session.state.message = Some(if classified.message.trim().is_empty() {
                        format(
                            locale,
                            "loginExited",
                            &[("code", &format!("{:?}", exit.code()))],
                        )
                    } else {
                        classified.message
                    });
                }
                Err(err) => {
                    session.state.phase = LoginSessionPhase::Error;
                    session.state.error_category = Some(CATEGORY_OTHER.to_string());
                    session.state.message = Some(format(
                        locale,
                        "loginWaitFailed",
                        &[("error", &err.to_string())],
                    ));
                }
            }
        });
    }
}
