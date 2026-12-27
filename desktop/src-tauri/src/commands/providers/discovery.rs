use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::i18n::{self, locale_from_app, Locale};
use crate::providers::{
    parse_claude_initialize_models, parse_codex_models_cache, parse_json_models,
    parse_models_lines, ProviderConfig, ProviderProtocol, ProviderRegistry,
};
use crate::state::AppState;

use super::args::ProviderIdArgs;
use super::model::DiscoverModelsResult;
use super::process::{resolve_program, resolve_user_path, BoundedRun};

const DISCOVER_TIMEOUT_SECS: u64 = 15;
pub(super) const CLAUDE_PROVIDER_ID: &str = "claude";
pub(super) const CLAUDE_INIT_REQUEST: &str =
    "{\"type\":\"control_request\",\"request_id\":\"vokia-init\",\"request\":{\"subtype\":\"initialize\"}}\n";

pub(crate) async fn discover_provider_models_exec(
    app: &AppHandle,
    args: ProviderIdArgs,
) -> Result<DiscoverModelsResult, String> {
    let locale = locale_from_app(app);
    let providers = app.state::<ProviderRegistry>();
    let provider = providers.get(&args.id).map_err(|error| error.to_string())?;
    let cached = provider.models.clone();
    let live_result = match provider.protocol {
        ProviderProtocol::ClaudeLive => discover_claude_models(locale, &provider.default_command).await,
        ProviderProtocol::CodexAppServer | ProviderProtocol::Acp => match discover_by_rpc(app, &provider).await {
            Some(Ok(models)) if !models.is_empty() => Ok(models),
            rpc_fallback => match discover_configured(locale, &provider).await {
                Some(result) => result,
                None => rpc_fallback.unwrap_or_else(|| Ok(Vec::new())),
            },
        },
        _ if provider.discovery.is_none() => return Ok(DiscoverModelsResult::cached(cached, None)),
        _ => discover_configured(locale, &provider).await.unwrap_or_else(|| Ok(Vec::new())),
    };
    Ok(match live_result {
        Ok(models) if !models.is_empty() => {
            let _ = providers.update_cached_models(&args.id, models.clone());
            DiscoverModelsResult::live(models)
        }
        Ok(_) => DiscoverModelsResult::cached(cached, Some(i18n::text(locale, "providers.discoveryEmpty").to_string())),
        Err(reason) => DiscoverModelsResult::cached(
            cached,
            Some(i18n::format(locale, "providers.discoveryFailed", &[("reason", &reason)])),
        ),
    })
}

async fn discover_by_rpc(app: &AppHandle, provider: &ProviderConfig) -> Option<Result<Vec<String>, String>> {
    let (program_path, base_args) = resolve_program(locale_from_app(app), &provider.default_command).ok()?;
    let state = app.try_state::<AppState>()?;
    state
        .sessions
        .adapters()
        .discover_models_for_provider(provider.protocol, &program_path, &base_args, Some(provider))
        .await
        .transpose()
}

// Fonte declarada pelo provedor: arquivo de cache tem prioridade sobre comando de listagem.
async fn discover_configured(locale: Locale, provider: &ProviderConfig) -> Option<Result<Vec<String>, String>> {
    let discovery = provider.discovery.as_ref()?;
    if let Some(cache_file) = discovery.cache_file.as_deref().filter(|path| !path.trim().is_empty()) {
        return Some(discover_from_cache_file(locale, cache_file, discovery.json_path.as_deref()));
    }
    if discovery.args.is_empty() {
        return None;
    }
    Some(
        discover_from_command(
            locale,
            &provider.id,
            &provider.default_command,
            &discovery.args,
            discovery.json_path.as_deref(),
        )
        .await,
    )
}

fn discover_from_cache_file(
    locale: Locale,
    cache_file: &str,
    json_path: Option<&str>,
) -> Result<Vec<String>, String> {
    let path = resolve_user_path(locale, cache_file)?;
    let text = std::fs::read_to_string(&path).map_err(|error| {
        i18n::format(
            locale,
            "providers.readFileFailed",
            &[("path", &path.display().to_string()), ("error", &error.to_string())],
        )
    })?;
    if json_path.is_some() {
        parse_json_models(&text, json_path)
    } else {
        parse_codex_models_cache(&text)
    }
}

pub(super) fn claude_initialize_args() -> [String; 8] {
    [
        "-p",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--verbose",
        "--permission-mode",
        "bypassPermissions",
    ]
    .map(str::to_string)
}

async fn discover_claude_models(locale: Locale, default_command: &str) -> Result<Vec<String>, String> {
    let (program_path, mut args) = resolve_program(locale, default_command)?;
    args.extend(claude_initialize_args());
    let output = BoundedRun::new(locale, Duration::from_secs(DISCOVER_TIMEOUT_SECS))
        .run_for_provider(CLAUDE_PROVIDER_ID, &program_path, &args, Some(CLAUDE_INIT_REQUEST))
        .await?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        if let Some(models) = parse_claude_initialize_models(line) {
            if !models.is_empty() {
                return Ok(models);
            }
        }
    }
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(i18n::format(locale, "providers.claudeInitializeFailed", &[("error", stderr.trim())]));
    }
    Ok(Vec::new())
}

async fn discover_from_command(
    locale: Locale,
    provider_id: &str,
    default_command: &str,
    discovery_args: &[String],
    json_path: Option<&str>,
) -> Result<Vec<String>, String> {
    let (program_path, mut args) = resolve_program(locale, default_command)?;
    args.extend(discovery_args.iter().cloned());
    let output = BoundedRun::new(locale, Duration::from_secs(DISCOVER_TIMEOUT_SECS))
        .run_for_provider(provider_id, &program_path, &args, None)
        .await?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(i18n::format(locale, "providers.discoveryCommandFailed", &[("error", stderr.trim())]));
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    if json_path.is_some() {
        parse_json_models(&stdout, json_path)
    } else {
        Ok(parse_models_lines(&stdout))
    }
}
