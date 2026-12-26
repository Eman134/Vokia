use std::fmt::Display;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};

use crate::agents::{write_atomic, CliPreset};

use super::config::{ProviderConfig, ProviderError};
use super::model::{names_family, ADVANCED_MODEL_KEYWORDS, BASIC_MODEL_KEYWORDS, INTERMEDIATE_MODEL_KEYWORDS};
use super::presets::{default_rate_limit_patterns, initial_providers};
use super::seed_upgrade::ANTIGRAVITY_ID;

pub(super) const PROVIDERS_FILE: &str = "providers.json";
pub(super) const PROVIDERS_FILE_TMP: &str = "providers.json.tmp";
pub(super) const FILE_VERSION: u32 = 1;
const GEMINI_FAMILY: &str = "gemini";

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ProvidersFile {
    pub(super) version: u32,
    pub(super) providers: Vec<ProviderConfig>,
}

pub struct ProviderRegistry {
    pub(super) file: Option<PathBuf>,
    pub(super) state: Mutex<Result<Vec<ProviderConfig>, String>>,
}

impl ProviderRegistry {
    pub fn load(dir: &Path) -> ProviderRegistry {
        let file = dir.join(PROVIDERS_FILE);
        let state = read_or_seed(dir, &file).map_err(|error| error.to_string());
        ProviderRegistry {
            file: Some(file),
            state: Mutex::new(state),
        }
    }

    #[cfg_attr(not(test), allow(dead_code))] // usado só nos testes
    pub fn seeded() -> ProviderRegistry {
        ProviderRegistry {
            file: None,
            state: Mutex::new(Ok(initial_providers())),
        }
    }

    pub fn list(&self) -> Result<Vec<ProviderConfig>, ProviderError> {
        match &*self.lock() {
            Ok(providers) => Ok(providers.clone()),
            Err(message) => Err(ProviderError::LoadFailed(message.clone())),
        }
    }

    pub fn get(&self, id: &str) -> Result<ProviderConfig, ProviderError> {
        let list = self.list()?;
        if let Some(found) = list.iter().find(|provider| provider.id == id) {
            return Ok(found.clone());
        }
        if id == "gemini" {
            if let Some(alias) = list.into_iter().find(|provider| provider.id == ANTIGRAVITY_ID) {
                return Ok(alias);
            }
        }
        Err(ProviderError::UnknownProvider(id.to_string()))
    }

    pub fn presets(&self) -> Result<Vec<CliPreset>, ProviderError> {
        Ok(self
            .list()?
            .into_iter()
            .map(ProviderConfig::into_preset)
            .collect())
    }

    pub fn save_provider(&self, config: ProviderConfig) -> Result<ProviderConfig, ProviderError> {
        self.commit(|providers| {
            match providers.iter_mut().find(|item| item.id == config.id) {
                Some(existing) => *existing = config.clone(),
                None => providers.push(config.clone()),
            }
            Ok(config)
        })
    }

    pub fn remove_provider(&self, id: &str) -> Result<(), ProviderError> {
        self.commit(|providers| {
            let index = providers
                .iter()
                .position(|item| item.id == id)
                .ok_or_else(|| ProviderError::UnknownProvider(id.to_string()))?;
            providers.remove(index);
            Ok(())
        })
    }

    pub fn set_enabled(
        &self,
        id: &str,
        enabled: bool,
        reason: Option<&str>,
    ) -> Result<ProviderConfig, ProviderError> {
        self.commit(|providers| {
            let target = find_mut(providers, id)?;
            target.enabled = enabled;
            target.disabled_reason = if enabled {
                None
            } else {
                reason
                    .map(str::trim)
                    .filter(|r| !r.is_empty())
                    .map(ToString::to_string)
            };
            Ok(target.clone())
        })
    }

    pub fn update_cached_models(&self, id: &str, models: Vec<String>) -> Result<(), ProviderError> {
        self.commit(|providers| {
            let target = find_mut(providers, id)?;
            target.models = models.clone();
            if !models.is_empty() {
                sync_model_defaults_from_discovered(target, &models);
            }
            Ok(())
        })
    }

    // Altera uma cópia e só a adota depois de gravada: falha de escrita não deixa a memória à frente do arquivo.
    fn commit<T>(
        &self,
        change: impl FnOnce(&mut Vec<ProviderConfig>) -> Result<T, ProviderError>,
    ) -> Result<T, ProviderError> {
        let mut state = self.lock();
        let providers = match &mut *state {
            Ok(providers) => providers,
            Err(message) => return Err(ProviderError::LoadFailed(message.clone())),
        };
        let mut next = providers.clone();
        let result = change(&mut next)?;
        if let Some(file) = &self.file {
            write_file(file, &next).map_err(ProviderError::SaveFailed)?;
        }
        *providers = next;
        Ok(result)
    }

    pub(super) fn lock(&self) -> MutexGuard<'_, Result<Vec<ProviderConfig>, String>> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

pub(super) fn load_failed(file: &Path, detail: impl Display) -> ProviderError {
    let file_str = file.display().to_string();
    let detail_str = detail.to_string();
    ProviderError::LoadFailed(crate::i18n::format(
        crate::i18n::Locale::PtBr,
        "providers.loadFailed",
        &[("file", &file_str), ("detail", &detail_str)],
    ))
}

fn pick_tier_model(models: &[String], keywords: &[&str], fallback: &str) -> String {
    for kw in keywords {
        if let Some(found) = models.iter().find(|m| names_family(&m.to_ascii_lowercase(), kw)) {
            return found.clone();
        }
    }
    fallback.to_string()
}

// O Antigravity também lista modelos Claude: os da própria família vêm antes, e os outros só entram se não houver nenhum.
fn preferred_models(provider_id: &str, models: &[String]) -> Vec<String> {
    if provider_id != ANTIGRAVITY_ID {
        return models.to_vec();
    }
    let own: Vec<String> = models
        .iter()
        .filter(|model| names_family(&model.to_ascii_lowercase(), GEMINI_FAMILY))
        .cloned()
        .collect();
    if own.is_empty() { models.to_vec() } else { own }
}

fn sync_model_defaults_from_discovered(target: &mut ProviderConfig, models: &[String]) {
    let has_model = |value: &str| !value.trim().is_empty() && models.iter().any(|m| m == value.trim());
    let preferred = preferred_models(&target.id, models);

    if !has_model(&target.default_model) {
        target.default_model = preferred[0].clone();
    }
    if !has_model(&target.tiers.basic) {
        target.tiers.basic = pick_tier_model(
            &preferred,
            BASIC_MODEL_KEYWORDS,
            &target.default_model,
        );
    }
    if !has_model(&target.tiers.intermediate) {
        target.tiers.intermediate = pick_tier_model(
            &preferred,
            INTERMEDIATE_MODEL_KEYWORDS,
            &target.default_model,
        );
    }
    if !has_model(&target.tiers.advanced) {
        target.tiers.advanced = pick_tier_model(
            &preferred,
            ADVANCED_MODEL_KEYWORDS,
            &preferred[0],
        );
    }
    if target.free_models.is_empty() {
        let free: Vec<String> = models
            .iter()
            .filter(|m| m.to_ascii_lowercase().ends_with("-free"))
            .cloned()
            .collect();
        if !free.is_empty() {
            target.free_models = free;
        }
    }
}

fn find_mut<'a>(providers: &'a mut [ProviderConfig], id: &str) -> Result<&'a mut ProviderConfig, ProviderError> {
    providers
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| ProviderError::UnknownProvider(id.to_string()))
}

pub(super) fn read_or_seed(dir: &Path, file: &Path) -> Result<Vec<ProviderConfig>, ProviderError> {
    if !file.exists() {
        let seeds = initial_providers();
        fs::create_dir_all(dir).map_err(|error| load_failed(file, error))?;
        write_file(file, &seeds).map_err(|detail| load_failed(file, detail))?;
        return Ok(seeds);
    }
    let text = fs::read_to_string(file).map_err(|error| load_failed(file, error))?;
    let raw_json: Option<serde_json::Value> = serde_json::from_str(&text).ok();
    let parsed: ProvidersFile = serde_json::from_str(&text).map_err(|error| load_failed(file, error))?;
    if parsed.version != FILE_VERSION {
        let ver = parsed.version.to_string();
        return Err(load_failed(
            file,
            crate::i18n::format(crate::i18n::Locale::PtBr, "providers.unknownVersion", &[("version", &ver)]),
        ));
    }
    let mut providers = parsed.providers;
    if upgrade_builtin_providers(&mut providers, raw_json.as_ref()) {
        write_file(file, &providers).map_err(|detail| load_failed(file, detail))?;
    }
    Ok(providers)
}

// Provedores embutidos acompanham o preset da versão atual sem perder o que o usuário configurou.
fn upgrade_builtin_providers(providers: &mut [ProviderConfig], raw_json: Option<&serde_json::Value>) -> bool {
    let defaults = default_rate_limit_patterns();
    let seeds = initial_providers();
    let mut updated = false;
    for provider in providers.iter_mut().filter(|provider| provider.builtin_seed) {
        updated |= provider.merge_rate_limit_patterns(&defaults);
        if let Some(seed) = seeds.iter().find(|seed| seed.id == provider.id) {
            let declares_web_search = declares_native_web_search(raw_json, &provider.id);
            updated |= provider.upgrade_from_seed(seed, declares_web_search);
        }
    }
    updated
}

// Só o que o arquivo gravou explicitamente é escolha do usuário; campo ausente segue o preset.
fn declares_native_web_search(raw_json: Option<&serde_json::Value>, id: &str) -> bool {
    raw_json
        .and_then(|value| value.get("providers"))
        .and_then(|value| value.as_array())
        .and_then(|items| items.iter().find(|item| item.get("id").and_then(|id| id.as_str()) == Some(id)))
        .is_some_and(|item| item.get("hasNativeWebSearch").is_some())
}

pub(super) fn write_file(file: &Path, providers: &[ProviderConfig]) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&ProvidersFile {
        version: FILE_VERSION,
        providers: providers.to_vec(),
    })
    .map_err(|error| error.to_string())?;
    write_atomic(file, PROVIDERS_FILE_TMP, &text)
}
