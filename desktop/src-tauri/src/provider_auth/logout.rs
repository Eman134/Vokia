use std::process::Stdio;
use std::time::Duration;

use tokio::time::timeout;

use super::executable::resolve_provider_executable;
use super::model::ProviderLogoutResult;
use super::texts::format;
use crate::claude::{base_command, kill_process_tree};
use crate::i18n::Locale;
use crate::provider_env::ProviderEnvRegistry;
use crate::providers::{ProviderConfig, ProviderLogoutSpec};

const LOGOUT_TIMEOUT_SECS: u64 = 10;

// O comando de logout é melhor esforço: se a CLI não responde a tempo, o processo é encerrado e o cofre já foi limpo.
async fn run_logout_command(locale: Locale, config: &ProviderConfig, spec: &ProviderLogoutSpec) {
    let Ok(resolved) = resolve_provider_executable(locale, &config.default_command) else {
        return;
    };
    let mut args = resolved.base_args;
    args.extend(spec.command_args.iter().cloned());
    let mut cmd = base_command(&resolved.program);
    cmd.args(&args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let Ok(mut child) = cmd.spawn() else {
        return;
    };
    let pid = child.id();
    if timeout(Duration::from_secs(LOGOUT_TIMEOUT_SECS), child.wait())
        .await
        .is_err()
    {
        if let Some(p) = pid {
            kill_process_tree(p);
        }
    }
}

pub async fn logout_provider(
    locale: Locale,
    config: &ProviderConfig,
    env_registry: &ProviderEnvRegistry,
) -> Result<ProviderLogoutResult, String> {
    let spec = config.logout.as_ref();
    if let Some(s) = spec {
        for var_name in &s.clear_env_vars {
            let _ = env_registry.delete_var(&config.id, var_name);
        }
        if !s.command_args.is_empty() {
            run_logout_command(locale, config, s).await;
        }
    }
    Ok(ProviderLogoutResult {
        ok: true,
        provider_id: config.id.clone(),
        shares_terminal_login: spec.is_some_and(|s| s.shares_terminal_login),
        warning: spec.and_then(|s| s.warning.clone()),
        message: format(locale, "loggedOut", &[("provider", &config.label)]),
    })
}
