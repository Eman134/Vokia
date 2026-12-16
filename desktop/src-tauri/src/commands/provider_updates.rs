use std::path::PathBuf;
use std::process::Stdio;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tokio::time::timeout;

use crate::provider_auth::{diagnose_provider_sync, resolve_provider_executable};
use crate::providers::{ProviderConfig, ProviderRegistry};

use super::providers::{discover_provider_models_exec, ProviderIdArgs};

const UPDATE_CHECK_TIMEOUT_SECS: u64 = 6;
const UPDATE_INSTALL_TIMEOUT_SECS: u64 = 120;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderUpdateInfo {
    pub id: String,
    pub label: String,
    pub installed: bool,
    pub current_version: Option<String>,
    pub latest_version: Option<String>,
    pub has_update: bool,
    pub update_command: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProviderUpdateResult {
    pub id: String,
    pub ok: bool,
    pub previous_version: Option<String>,
    pub current_version: Option<String>,
    pub models: Vec<String>,
    pub output: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone)]
struct UpdatePlan {
    program: String,
    args: Vec<String>,
    display_command: String,
}

#[derive(Deserialize)]
struct NpmLatestResponse {
    version: Option<String>,
}

pub fn parse_semver(raw: &str) -> Option<(u64, u64, u64)> {
    let bytes = raw.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i].is_ascii_digit() {
            let slice = &raw[i..];
            let mut parts = slice.split(|c: char| !c.is_ascii_digit());
            if let (Some(a), Some(b), Some(c)) = (parts.next(), parts.next(), parts.next()) {
                if !a.is_empty() && !b.is_empty() && !c.is_empty() {
                    let expected_prefix = format!("{a}.{b}.{c}");
                    if slice.starts_with(&expected_prefix) {
                        if let (Ok(maj), Ok(min), Ok(pat)) =
                            (a.parse::<u64>(), b.parse::<u64>(), c.parse::<u64>())
                        {
                            return Some((maj, min, pat));
                        }
                    }
                }
            }
        }
        i += 1;
    }
    None
}

pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
    }
}

fn npm_package_for_provider(id: &str) -> Option<&'static str> {
    match id {
        "codex" => Some("@openai/codex"),
        "claude" => Some("@anthropic-ai/claude-code"),
        "gemini-cli" => Some("@google/gemini-cli"),
        "opencode" => Some("opencode-ai"),
        _ => None,
    }
}

fn brew_formula_for_provider(id: &str) -> Option<(&'static str, bool)> {
    match id {
        "codex" => Some(("codex", false)),
        "claude" => Some(("claude-code", true)),
        "gemini-cli" => Some(("gemini-cli", false)),
        "opencode" => Some(("opencode", false)),
        _ => None,
    }
}

fn path_looks_like_homebrew(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.contains("/opt/homebrew/")
        || lower.contains("/cellar/")
        || lower.contains("/linuxbrew/")
}

fn path_looks_like_npm(path: &str) -> bool {
    let lower = path.to_ascii_lowercase().replace('\\', "/");
    lower.contains("node_modules")
        || lower.contains("/npm/")
        || lower.contains("/pnpm/")
        || lower.contains("/.bun/")
        || lower.ends_with(".ps1")
        || lower.ends_with(".cmd")
}

fn build_update_plan(
    provider: &ProviderConfig,
    executable_path: Option<&str>,
) -> Option<UpdatePlan> {
    let exec = executable_path.unwrap_or("");
    if path_looks_like_homebrew(exec) {
        if let Some((formula, is_cask)) = brew_formula_for_provider(&provider.id) {
            let mut args = vec!["upgrade".to_string()];
            if is_cask {
                args.push("--cask".to_string());
            }
            args.push(formula.to_string());
            let display = format!("brew {}", args.join(" "));
            return Some(UpdatePlan {
                program: "brew".to_string(),
                args,
                display_command: display,
            });
        }
    }

    let npm_pkg = npm_package_for_provider(&provider.id);
    let prefer_native = matches!(provider.id.as_str(), "claude" | "opencode" | "antigravity");

    if prefer_native && !path_looks_like_npm(exec) {
        let (subcmd, program) = match provider.id.as_str() {
            "claude" => ("update", executable_path.unwrap_or(&provider.default_command)),
            "opencode" => ("upgrade", executable_path.unwrap_or(&provider.default_command)),
            "antigravity" => ("update", executable_path.unwrap_or(&provider.default_command)),
            _ => unreachable!(),
        };
        return Some(UpdatePlan {
            program: program.to_string(),
            args: vec![subcmd.to_string()],
            display_command: format!("{} {subcmd}", provider.default_command),
        });
    }

    if provider.id == "codex" && !path_looks_like_npm(exec) {
        let lower = exec.to_ascii_lowercase().replace('\\', "/");
        if cfg!(target_os = "windows") && lower.contains("openai/codex") {
            let args = vec![
                "upgrade".to_string(),
                "--id".to_string(),
                "OpenAI.Codex".to_string(),
                "--accept-source-agreements".to_string(),
                "--accept-package-agreements".to_string(),
            ];
            return Some(UpdatePlan {
                program: "winget".to_string(),
                args,
                display_command: "winget upgrade --id OpenAI.Codex".to_string(),
            });
        }
    }

    if let Some(pkg) = npm_pkg {
        let spec = format!("{pkg}@latest");
        return Some(UpdatePlan {
            program: "npm".to_string(),
            args: vec!["install".to_string(), "-g".to_string(), spec.clone()],
            display_command: format!("npm install -g {spec}"),
        });
    }

    None
}

async fn fetch_npm_latest_version(
    client: &reqwest::Client,
    package: &str,
    locale: crate::i18n::Locale,
) -> Result<String, String> {
    let url = format!("https://registry.npmjs.org/{package}/latest");
    let response = client
        .get(&url)
        .header("Accept", "application/json")
        .send()
        .await
        .map_err(|err| {
            crate::i18n::format(
                locale,
                "providerUpdates.npmRegistryFailed",
                &[("error", &err.to_string())],
            )
        })?;
    if !response.status().is_success() {
        return Err(crate::i18n::format(
            locale,
            "providerUpdates.npmRegistryHttp",
            &[("status", &response.status().to_string())],
        ));
    }
    let parsed: NpmLatestResponse = response.json().await.map_err(|err| {
        crate::i18n::format(
            locale,
            "providerUpdates.npmRegistryInvalid",
            &[("error", &err.to_string())],
        )
    })?;
    parsed
        .version
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .ok_or_else(|| crate::i18n::text(locale, "providerUpdates.npmRegistryMissingVersion").to_string())
}

async fn check_single_provider_update(
    client: &reqwest::Client,
    provider: ProviderConfig,
    locale: crate::i18n::Locale,
) -> ProviderUpdateInfo {
    let resolved = resolve_provider_executable(locale, &provider.default_command).ok();
    let executable_path = resolved
        .as_ref()
        .map(|r| r.program.to_string_lossy().into_owned());
    let plan = build_update_plan(&provider, executable_path.as_deref());

    let diag = diagnose_provider_sync(locale, &provider, None);
    if !diag.installed {
        return ProviderUpdateInfo {
            id: provider.id,
            label: provider.label,
            installed: false,
            current_version: None,
            latest_version: None,
            has_update: false,
            update_command: plan.map(|p| p.display_command),
            error: None,
        };
    }

    let current_version = diag
        .version
        .as_deref()
        .and_then(parse_semver)
        .map(|(a, b, c)| format!("{a}.{b}.{c}"))
        .or(diag.version.clone());

    let Some(package) = npm_package_for_provider(&provider.id) else {
        return ProviderUpdateInfo {
            id: provider.id,
            label: provider.label,
            installed: true,
            current_version,
            latest_version: None,
            has_update: false,
            update_command: plan.map(|p| p.display_command),
            error: None,
        };
    };

    match fetch_npm_latest_version(client, package, locale).await {
        Ok(latest_raw) => {
            let latest_clean = parse_semver(&latest_raw)
                .map(|(a, b, c)| format!("{a}.{b}.{c}"))
                .unwrap_or(latest_raw);
            let has_update = current_version
                .as_deref()
                .is_some_and(|cur| is_newer_version(cur, &latest_clean));
            ProviderUpdateInfo {
                id: provider.id,
                label: provider.label,
                installed: true,
                current_version,
                latest_version: Some(latest_clean),
                has_update,
                update_command: plan.map(|p| p.display_command),
                error: None,
            }
        }
        Err(err) => ProviderUpdateInfo {
            id: provider.id,
            label: provider.label,
            installed: true,
            current_version,
            latest_version: None,
            has_update: false,
            update_command: plan.map(|p| p.display_command),
            error: Some(err),
        },
    }
}

#[tauri::command]
pub async fn check_provider_updates(
    app: AppHandle,
    id: Option<String>,
) -> Result<Vec<ProviderUpdateInfo>, String> {
    let locale = crate::i18n::locale_from_app(&app);
    let registry = app.state::<ProviderRegistry>();
    let targets = match id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(target_id) => vec![registry.get(target_id).map_err(|e| e.to_string())?],
        None => registry
            .list()
            .map_err(|e| e.to_string())?
            .into_iter()
            .filter(|p| p.enabled)
            .collect(),
    };

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(UPDATE_CHECK_TIMEOUT_SECS))
        .user_agent("Vokia")
        .build()
        .map_err(|e| format!("Falha ao criar cliente HTTP: {e}"))?;

    let mut handles = Vec::with_capacity(targets.len());
    for provider in targets {
        let client_ref = client.clone();
        handles.push(tokio::spawn(async move {
            check_single_provider_update(&client_ref, provider, locale).await
        }));
    }

    let mut results = Vec::with_capacity(handles.len());
    for handle in handles {
        if let Ok(info) = handle.await {
            results.push(info);
        }
    }
    Ok(results)
}

fn spawn_hidden_command(program: &str, args: &[String]) -> tokio::process::Command {
    #[cfg(target_os = "windows")]
    let mut cmd = {
        let program_path = PathBuf::from(program);
        let is_script = program_path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("cmd") || e.eq_ignore_ascii_case("bat"));
        if is_script || program == "npm" {
            let mut c = tokio::process::Command::new("cmd");
            c.arg("/C").arg(program).args(args);
            c
        } else {
            let mut c = tokio::process::Command::new(program);
            c.args(args);
            c
        }
    };
    #[cfg(not(target_os = "windows"))]
    let mut cmd = {
        let mut c = tokio::process::Command::new(program);
        c.args(args);
        c
    };

    #[cfg(target_os = "windows")]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd.stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    cmd
}

#[tauri::command]
pub async fn install_provider_update(
    app: AppHandle,
    id: String,
) -> Result<InstallProviderUpdateResult, String> {
    let locale = crate::i18n::locale_from_app(&app);
    let registry = app.state::<ProviderRegistry>();
    let provider = registry.get(&id).map_err(|e| e.to_string())?;
    let prev_diag = diagnose_provider_sync(locale, &provider, None);
    let previous_version = prev_diag
        .version
        .as_deref()
        .and_then(parse_semver)
        .map(|(a, b, c)| format!("{a}.{b}.{c}"))
        .or(prev_diag.version.clone());

    let resolved = resolve_provider_executable(locale, &provider.default_command).ok();
    let executable_path = resolved
        .as_ref()
        .map(|r| r.program.to_string_lossy().into_owned());

    let Some(plan) = build_update_plan(&provider, executable_path.as_deref()) else {
        return Err(crate::i18n::format(
            locale,
            "providerUpdates.noAutoUpdateCommand",
            &[("label", &provider.label)],
        ));
    };

    let mut cmd = spawn_hidden_command(&plan.program, &plan.args);
    let timeout_secs = UPDATE_INSTALL_TIMEOUT_SECS.to_string();
    let output = timeout(
        Duration::from_secs(UPDATE_INSTALL_TIMEOUT_SECS),
        cmd.output(),
    )
    .await
    .map_err(|_| {
        crate::i18n::format(
            locale,
            "providerUpdates.updateTimedOut",
            &[("label", &provider.label), ("seconds", &timeout_secs)],
        )
    })?
    .map_err(|e| {
        crate::i18n::format(
            locale,
            "providerUpdates.commandExecFailed",
            &[("command", &plan.display_command), ("error", &e.to_string())],
        )
    })?;

    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
    let combined_output = [stdout, stderr]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n");

    if !output.status.success() {
        return Ok(InstallProviderUpdateResult {
            id: provider.id,
            ok: false,
            previous_version: previous_version.clone(),
            current_version: previous_version,
            models: provider.models,
            output: combined_output.clone(),
            error: Some(if combined_output.is_empty() {
                crate::i18n::format(
                    locale,
                    "providerUpdates.commandFailed",
                    &[("command", &plan.display_command)],
                )
            } else {
                combined_output
            }),
        });
    }

    let after_diag = diagnose_provider_sync(locale, &provider, None);
    let current_version = after_diag
        .version
        .as_deref()
        .and_then(parse_semver)
        .map(|(a, b, c)| format!("{a}.{b}.{c}"))
        .or(after_diag.version);

    let models = match discover_provider_models_exec(&app, ProviderIdArgs { id: id.clone() }).await {
        Ok(res) => res.models,
        Err(_) => provider.models,
    };

    Ok(InstallProviderUpdateResult {
        id,
        ok: true,
        previous_version,
        current_version,
        models,
        output: combined_output,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_semver_from_cli_outputs() {
        assert_eq!(parse_semver("codex-cli 0.174.0"), Some((0, 174, 0)));
        assert_eq!(parse_semver("2.1.347 (Claude Code)"), Some((2, 1, 347)));
        assert_eq!(parse_semver("v1.19.6"), Some((1, 19, 6)));
        assert_eq!(parse_semver("0.70.0"), Some((0, 70, 0)));
        assert_eq!(parse_semver("no-version"), None);
    }

    #[test]
    fn compares_versions_correctly() {
        assert!(is_newer_version("0.174.0", "0.175.0"));
        assert!(is_newer_version("2.1.346 (Claude Code)", "2.1.347"));
        assert!(!is_newer_version("2.1.347", "2.1.347"));
        assert!(!is_newer_version("2.1.347", "2.1.346"));
    }

    #[test]
    fn detects_npm_and_native_update_plans() {
        let reg = ProviderRegistry::seeded();
        let claude = reg.get("claude").unwrap();
        let native_claude = build_update_plan(&claude, Some("C:\\Users\\me\\.local\\bin\\claude.exe")).unwrap();
        assert_eq!(native_claude.display_command, "claude update");

        let npm_claude = build_update_plan(&claude, Some("C:\\Users\\me\\AppData\\Roaming\\npm\\claude.ps1")).unwrap();
        assert_eq!(npm_claude.display_command, "npm install -g @anthropic-ai/claude-code@latest");

        let codex = reg.get("codex").unwrap();
        let npm_codex = build_update_plan(&codex, Some("/usr/local/lib/node_modules/@openai/codex/bin/codex.js")).unwrap();
        assert_eq!(npm_codex.display_command, "npm install -g @openai/codex@latest");
    }
}
