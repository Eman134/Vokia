use super::names::check_env_var_name;
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::PoisonError;

pub(super) static ACTIVE_PROVIDER_ENV_CACHE: OnceLock<
    Mutex<BTreeMap<String, BTreeMap<String, String>>>,
> = OnceLock::new();

pub(super) fn global_env_cache() -> &'static Mutex<BTreeMap<String, BTreeMap<String, String>>> {
    ACTIVE_PROVIDER_ENV_CACHE.get_or_init(|| Mutex::new(BTreeMap::new()))
}

pub fn global_provider_env_map(provider_id: &str) -> BTreeMap<String, String> {
    let guard = global_env_cache()
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    guard.get(provider_id).cloned().unwrap_or_default()
}

pub fn apply_global_provider_env(provider_id: &str, cmd: &mut tokio::process::Command) {
    let env_map = global_provider_env_map(provider_id);
    if !env_map.is_empty() {
        apply_provider_env(cmd, &env_map);
    }
}

pub fn apply_provider_env(cmd: &mut tokio::process::Command, env_map: &BTreeMap<String, String>) {
    for (key, value) in env_map {
        if check_env_var_name(key).is_ok() {
            cmd.env(key, value);
        }
    }
}
