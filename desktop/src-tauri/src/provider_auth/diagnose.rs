use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::sync::{LazyLock, Mutex, PoisonError};

use super::classify::{classify_auth_diagnostic_error, CATEGORY_OTHER};
use super::executable::{resolve_provider_executable, user_path};
use super::model::{ProviderDiagnosticResult, ProviderDiagnosticState, ResolvedExecutable};
use super::texts::text;
use crate::i18n::Locale;
use crate::provider_env::ProviderEnvRegistry;
use crate::providers::{ProviderAuthProbe, ProviderConfig};

type VersionProbe = Result<Option<String>, (String, String)>;

// Última resposta de `--version` por executável: a lista de provedores a mostra sem abrir processo.
static LAST_PROBES: LazyLock<Mutex<HashMap<ResolvedExecutable, VersionProbe>>> = LazyLock::new(Mutex::default);

fn probe_signals_login(
    probe: &ProviderAuthProbe,
    config: &ProviderConfig,
    env_registry: Option<&ProviderEnvRegistry>,
) -> bool {
    let has_process_env = probe.env_vars.iter().any(|name| {
        std::env::var(name)
            .ok()
            .is_some_and(|value| !value.trim().is_empty())
    });
    let has_stored_env =
        env_registry.is_some_and(|reg| reg.has_saved_var(&config.id, &probe.env_vars));
    let has_cred_file = probe.credential_files.iter().any(|rel| {
        user_path(rel)
            .and_then(|path| std::fs::metadata(path).ok())
            .is_some_and(|meta| meta.is_file() && meta.len() > 0)
    });
    has_process_env || has_stored_env || has_cred_file
}

/// Executa a CLI para conferir a versão; demora o que ela demorar para responder.
pub fn diagnose_provider_sync(
    locale: Locale,
    config: &ProviderConfig,
    env_registry: Option<&ProviderEnvRegistry>,
) -> ProviderDiagnosticResult {
    diagnose_with(locale, config, env_registry, |resolved| {
        let probe = probe_version_sync(locale, &resolved.program, &resolved.base_args, config);
        LAST_PROBES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(resolved.clone(), probe.clone());
        probe
    })
}

/// Só olha arquivos e ambiente; a versão e o erro da CLI são os da última verificação, se houve uma.
pub fn diagnose_provider_quick(
    locale: Locale,
    config: &ProviderConfig,
    env_registry: Option<&ProviderEnvRegistry>,
) -> ProviderDiagnosticResult {
    diagnose_with(locale, config, env_registry, |resolved| {
        LAST_PROBES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(resolved)
            .cloned()
            .unwrap_or(Ok(None))
    })
}

fn diagnose_with(
    locale: Locale,
    config: &ProviderConfig,
    env_registry: Option<&ProviderEnvRegistry>,
    probe_version: impl FnOnce(&ResolvedExecutable) -> VersionProbe,
) -> ProviderDiagnosticResult {
    let Ok(resolved) = resolve_provider_executable(locale, &config.default_command) else {
        let detail = config
            .install_hint
            .clone()
            .unwrap_or_else(|| text(locale, "cliNotFound"));
        return ProviderDiagnosticResult::not_installed(detail);
    };
    let version = match probe_version(&resolved) {
        Ok(version) => version,
        Err((category, message)) => {
            return ProviderDiagnosticResult::probe_failed(&resolved, category, message)
        }
    };
    diagnose_auth(locale, config, env_registry, &resolved, version)
}

fn diagnose_auth(
    locale: Locale,
    config: &ProviderConfig,
    env_registry: Option<&ProviderEnvRegistry>,
    resolved: &ResolvedExecutable,
    version: Option<String>,
) -> ProviderDiagnosticResult {
    let connected = |detail: Option<String>| {
        ProviderDiagnosticResult::installed(
            ProviderDiagnosticState::Connected,
            resolved,
            version.clone(),
            detail,
        )
    };
    let Some(probe) = &config.auth_probe else {
        return connected(None);
    };
    if probe_signals_login(probe, config, env_registry) {
        return connected(None);
    }
    if probe.free_without_login {
        return connected(Some(text(locale, "freeNoLogin")));
    }
    ProviderDiagnosticResult::installed(
        ProviderDiagnosticState::InstalledSignedOut,
        resolved,
        version,
        Some(text(locale, "signedOut")),
    )
}

fn probe_version_sync(
    locale: Locale,
    program: &Path,
    base_args: &[String],
    config: &ProviderConfig,
) -> VersionProbe {
    let version_args = config
        .auth_diagnostics
        .as_ref()
        .map(|d| d.version_args.clone())
        .filter(|args| !args.is_empty())
        .unwrap_or_else(|| vec!["--version".to_string()]);

    let mut cmd = crate::silent_process::configure_std_command(program);
    cmd.args(base_args)
        .args(&version_args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    let Ok(output) = cmd.output() else {
        return Ok(None);
    };
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    if !output.status.success() {
        let combined = format!("{stdout}\n{stderr}");
        let classified =
            classify_auth_diagnostic_error(locale, &combined, config.auth_diagnostics.as_ref());
        if classified.category != CATEGORY_OTHER {
            return Err((classified.category, classified.message));
        }
        return Ok(None);
    }
    let first_line = stdout
        .lines()
        .chain(stderr.lines())
        .map(str::trim)
        .find(|line| !line.is_empty())
        .map(ToString::to_string);
    Ok(first_line)
}
