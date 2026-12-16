use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::i18n::{self, locale_from_app, Locale};
use crate::orchestrator::fallback::ask_with_fallback;
use crate::providers::ProviderConfig;
use crate::state::AppState;

use super::args::{BuildSetupPromptArgs, InspectCliArgs};
use super::catalog::validate_provider_config;
use super::model::InspectCliResult;
use super::process::{split_command, BoundedRun};

pub(super) const INSPECT_TIMEOUT_SECS: u64 = 5;
pub(super) const MAX_HELP_BYTES: usize = 8192;

pub(crate) async fn inspect_cli_exec(app: &AppHandle, args: InspectCliArgs) -> Result<InspectCliResult, String> {
    inspect_command(locale_from_app(app), &args.command).await
}

pub(crate) async fn inspect_command(locale: Locale, command: &str) -> Result<InspectCliResult, String> {
    let (program, mut base_args) = split_command(locale, command)?;
    let Ok(program_path) = which::which(&program) else {
        return Ok(InspectCliResult {
            found: false,
            program_path: None,
            help_text: String::new(),
        });
    };

    base_args.push("--help".to_string());
    let output = BoundedRun::new(locale, Duration::from_secs(INSPECT_TIMEOUT_SECS))
        .run(&program_path, &base_args)
        .await?;

    let mut combined = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !stderr.trim().is_empty() {
        if !combined.is_empty() {
            combined.push('\n');
        }
        combined.push_str(&stderr);
    }

    Ok(InspectCliResult {
        found: true,
        program_path: Some(program_path.display().to_string()),
        help_text: truncate_utf8(&combined, MAX_HELP_BYTES),
    })
}

pub(crate) fn build_setup_prompt_exec(app: &AppHandle, args: BuildSetupPromptArgs) -> String {
    setup_prompt(locale_from_app(app), &args)
}

pub(crate) fn setup_prompt(locale: Locale, args: &BuildSetupPromptArgs) -> String {
    let clipped_help = truncate_utf8(&args.help_text, MAX_HELP_BYTES);
    i18n::format(
        locale,
        "prompts.providerSetup",
        &[("cliName", &args.cli_name), ("command", &args.command), ("helpText", &clipped_help)],
    )
}

pub(crate) async fn auto_configure_provider_exec(
    app: &AppHandle,
    args: BuildSetupPromptArgs,
) -> Result<ProviderConfig, String> {
    let state = app.state::<AppState>();
    let prompt = setup_prompt(locale_from_app(app), &args);
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|error| error.to_string())?;
    let locale = crate::i18n::locale_from_app(app);
    let profile = team
        .profile(&Agent::ember())
        .or_else(|| team.profiles().first())
        .ok_or_else(|| crate::i18n::text(locale, "providers.noAgentForAutoConfig").to_string())?;

    let reply = ask_with_fallback(app, &state, &profile.id, profile, &prompt, "")
        .await
        .map_err(|error| {
            crate::i18n::format(
                locale,
                "providers.autoConfigAgentFailed",
                &[("error", &error.to_string())],
            )
        })?;

    let json_slice = extract_json_object(&reply.text)
        .ok_or_else(|| crate::i18n::text(locale, "providers.autoConfigInvalidJsonResponse").to_string())?;
    let config: ProviderConfig = serde_json::from_str(json_slice).map_err(|error| {
        crate::i18n::format(
            locale,
            "providers.autoConfigGeneratedJsonInvalid",
            &[("error", &error.to_string())],
        )
    })?;
    validate_provider_config(locale, &config)?;
    Ok(config)
}

pub(super) fn truncate_utf8(input: &str, max_bytes: usize) -> String {
    if input.len() <= max_bytes {
        return input.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !input.is_char_boundary(end) {
        end -= 1;
    }
    input[..end].to_string()
}

pub(super) fn extract_json_object(text: &str) -> Option<&str> {
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end > start {
        Some(&text[start..=end])
    } else {
        None
    }
}
