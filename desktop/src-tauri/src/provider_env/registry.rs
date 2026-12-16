use super::global_env::global_env_cache;
use super::names::check_env_var_name;
use super::names::validate_env_var_name;
use super::redaction::{register_sensitive_secret, unregister_sensitive_secret};
use super::seal::{delete_os_secret, seal_secret, unseal_entry};
use super::store::{
    now_millis, read_env_file, write_env_file, ProviderEnvFile, StoredEnvEntry, FILE_VERSION,
};
use super::texts::{format, text};
use crate::i18n::Locale;
use serde::Deserialize;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::PoisonError;

pub(super) const ENV_FILE: &str = "provider_env.json";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderEnvVarView {
    pub key: String,
    pub sensitive: bool,
    pub stored: bool,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub storage_kind: Option<String>,
}

pub struct ProviderEnvRegistry {
    file: Option<PathBuf>,
    state: Mutex<ProviderEnvFile>,
}

impl ProviderEnvRegistry {
    pub fn load(dir: &Path) -> Self {
        let file = dir.join(ENV_FILE);
        let state = read_env_file(&file).unwrap_or_else(|_| ProviderEnvFile {
            version: FILE_VERSION,
            providers: BTreeMap::new(),
        });
        let registry = Self {
            file: Some(file),
            state: Mutex::new(state),
        };
        registry.register_all_secrets_for_redaction();
        registry.sync_all_global_cache();
        registry
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn in_memory() -> Self {
        Self {
            file: None,
            state: Mutex::new(ProviderEnvFile {
                version: FILE_VERSION,
                providers: BTreeMap::new(),
            }),
        }
    }

    fn register_all_secrets_for_redaction(&self) {
        let entries: Vec<(String, StoredEnvEntry)> = {
            let guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            guard
                .providers
                .iter()
                .flat_map(|(pid, list)| list.iter().map(move |e| (pid.clone(), e.clone())))
                .collect()
        };
        for (pid, entry) in entries {
            if entry.sensitive {
                if let Ok(Some(val)) = unseal_entry(&pid, &entry) {
                    register_sensitive_secret(&val);
                }
            }
        }
    }

    pub fn list_vars(&self, provider_id: &str) -> Vec<ProviderEnvVarView> {
        let entries = {
            let guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            guard
                .providers
                .get(provider_id)
                .cloned()
                .unwrap_or_default()
        };
        entries
            .into_iter()
            .map(|entry| {
                if entry.sensitive {
                    match unseal_entry(provider_id, &entry) {
                        Ok(Some(secret)) => {
                            register_sensitive_secret(&secret);
                            ProviderEnvVarView {
                                key: entry.key,
                                sensitive: true,
                                stored: true,
                                status: "saved".to_string(),
                                value: None,
                                storage_kind: Some(entry.storage_kind),
                            }
                        }
                        _ => ProviderEnvVarView {
                            key: entry.key,
                            sensitive: true,
                            stored: false,
                            status: "unreadable".to_string(),
                            value: None,
                            storage_kind: Some(entry.storage_kind),
                        },
                    }
                } else {
                    ProviderEnvVarView {
                        key: entry.key,
                        sensitive: false,
                        stored: entry.plain_value.is_some(),
                        status: if entry.plain_value.is_some() {
                            "saved".to_string()
                        } else {
                            "missing".to_string()
                        },
                        value: entry.plain_value,
                        storage_kind: Some("plain".to_string()),
                    }
                }
            })
            .collect()
    }

    pub fn set_var(
        &self,
        locale: Locale,
        provider_id: &str,
        raw_key: &str,
        value: &str,
        sensitive: bool,
    ) -> Result<ProviderEnvVarView, String> {
        let pid = provider_id.trim();
        if pid.is_empty() {
            return Err(text(locale, "providerRequired"));
        }
        let key = validate_env_var_name(locale, raw_key)?;
        let trimmed_val = value.trim();
        if trimmed_val.is_empty() {
            return Err(format(locale, "valueEmpty", &[("key", &key)]));
        }

        let now_ms = now_millis();
        let entry = if sensitive {
            register_sensitive_secret(trimmed_val);
            let (storage_kind, sealed_hex) = seal_secret(locale, pid, &key, trimmed_val)?;
            StoredEnvEntry {
                key: key.clone(),
                sensitive: true,
                plain_value: None,
                sealed_hex,
                storage_kind,
                updated_at_ms: now_ms,
            }
        } else {
            StoredEnvEntry {
                key: key.clone(),
                sensitive: false,
                plain_value: Some(trimmed_val.to_string()),
                sealed_hex: None,
                storage_kind: "plain".to_string(),
                updated_at_ms: now_ms,
            }
        };

        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = guard.clone();
        let list = next.providers.entry(pid.to_string()).or_default();
        if let Some(existing) = list.iter_mut().find(|item| item.key == key) {
            *existing = entry.clone();
        } else {
            list.push(entry.clone());
        }
        list.sort_by(|a, b| a.key.cmp(&b.key));
        if let Some(file) = &self.file {
            write_env_file(file, &next)?;
        }
        *guard = next;
        drop(guard);
        self.sync_provider_global_cache(pid);

        Ok(ProviderEnvVarView {
            key,
            sensitive,
            stored: true,
            status: "saved".to_string(),
            value: if sensitive {
                None
            } else {
                Some(trimmed_val.to_string())
            },
            storage_kind: Some(entry.storage_kind),
        })
    }

    pub fn delete_var(&self, provider_id: &str, raw_key: &str) -> Result<bool, String> {
        let pid = provider_id.trim();
        let key = raw_key.trim();
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = guard.clone();
        let removed_entry = next.providers.get_mut(pid).and_then(|list| {
            let pos = list.iter().position(|item| item.key == key)?;
            Some(list.remove(pos))
        });
        let Some(entry) = removed_entry else {
            return Ok(false);
        };
        if entry.sensitive {
            if let Ok(Some(secret)) = unseal_entry(pid, &entry) {
                unregister_sensitive_secret(&secret);
            }
            delete_os_secret(pid, &entry.key, &entry.storage_kind);
        }
        if let Some(file) = &self.file {
            write_env_file(file, &next)?;
        }
        *guard = next;
        drop(guard);
        self.sync_provider_global_cache(pid);
        Ok(true)
    }

    fn sync_all_global_cache(&self) {
        let provider_ids: Vec<String> = {
            let guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            guard.providers.keys().cloned().collect()
        };
        for pid in provider_ids {
            self.sync_provider_global_cache(&pid);
        }
    }

    fn sync_provider_global_cache(&self, provider_id: &str) {
        let resolved = self.resolve_env_for_provider(provider_id);
        let mut cache = global_env_cache()
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if resolved.is_empty() {
            cache.remove(provider_id);
        } else {
            cache.insert(provider_id.to_string(), resolved);
        }
    }

    pub fn resolve_env_for_provider(&self, provider_id: &str) -> BTreeMap<String, String> {
        let entries = {
            let guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            guard
                .providers
                .get(provider_id)
                .cloned()
                .unwrap_or_default()
        };
        let mut map = BTreeMap::new();
        for entry in entries {
            if check_env_var_name(&entry.key).is_err() {
                continue;
            }
            if entry.sensitive {
                if let Ok(Some(secret)) = unseal_entry(provider_id, &entry) {
                    register_sensitive_secret(&secret);
                    map.insert(entry.key, secret);
                }
            } else if let Some(val) = entry.plain_value {
                map.insert(entry.key, val);
            }
        }
        map
    }

    pub fn has_saved_var(&self, provider_id: &str, keys: &[String]) -> bool {
        let entries = {
            let guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            guard
                .providers
                .get(provider_id)
                .cloned()
                .unwrap_or_default()
        };
        entries.iter().any(|entry| {
            keys.iter().any(|k| k == &entry.key)
                && if entry.sensitive {
                    unseal_entry(provider_id, entry)
                        .ok()
                        .flatten()
                        .is_some_and(|v| !v.trim().is_empty())
                } else {
                    entry
                        .plain_value
                        .as_deref()
                        .is_some_and(|v| !v.trim().is_empty())
                }
        })
    }
}
