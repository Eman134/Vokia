use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::db::{Db, SETTING_ADVISOR_CONFIG};
use crate::providers::ModelTier;

const DEFAULT_MAX_CONSULTS_PER_STEP: u32 = 3;
const MAX_CONSULTS_PER_STEP_LIMIT: u32 = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AdvisorMode {
    Off,
    Ask,
    Auto,
}

// O que o Advisor faz num projeto e com que nível de modelo: `light_tier` serve triagem e tarefas leves; `consult_tier`, consulta e revisão.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AdvisorSettings {
    pub mode: AdvisorMode,
    pub triage: bool,
    pub review: bool,
    pub reevaluate: bool,
    pub handoff_qa: bool,
    pub light_tier: ModelTier,
    pub consult_tier: ModelTier,
    pub max_consults_per_step: u32,
}

impl Default for AdvisorSettings {
    fn default() -> Self {
        Self {
            mode: AdvisorMode::Off,
            triage: true,
            review: true,
            reevaluate: true,
            handoff_qa: true,
            light_tier: ModelTier::Basic,
            consult_tier: ModelTier::Intermediate,
            max_consults_per_step: DEFAULT_MAX_CONSULTS_PER_STEP,
        }
    }
}

impl AdvisorSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !(1..=MAX_CONSULTS_PER_STEP_LIMIT).contains(&self.max_consults_per_step) {
            return Err(format!(
                "O limite de consultas ao Advisor por etapa fica entre 1 e {MAX_CONSULTS_PER_STEP_LIMIT}."
            ));
        }
        Ok(())
    }
}

// Padrão do app mais ajustes por projeto (chave: id do projeto): projeto sem ajuste herda o padrão.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AdvisorConfig {
    pub defaults: AdvisorSettings,
    pub projects: HashMap<String, AdvisorSettings>,
}

impl AdvisorConfig {
    pub fn load(db: &Db) -> Self {
        db.load_settings()
            .ok()
            .and_then(|settings| settings.get(SETTING_ADVISOR_CONFIG).cloned())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, db: &Db) -> Result<(), String> {
        let raw = serde_json::to_string(self).map_err(|error| error.to_string())?;
        db.save_setting(SETTING_ADVISOR_CONFIG, &raw)
            .map_err(|error| error.to_string())
    }

    pub fn settings_for(&self, project_id: i64) -> &AdvisorSettings {
        self.projects.get(&project_id.to_string()).unwrap_or(&self.defaults)
    }

    // `None` devolve o projeto ao padrão do app; sem projeto, troca o próprio padrão.
    pub fn with_settings(mut self, project_id: Option<i64>, settings: Option<AdvisorSettings>) -> Result<Self, String> {
        if let Some(settings) = &settings {
            settings.validate()?;
        }
        match (project_id, settings) {
            (Some(id), Some(settings)) => {
                self.projects.insert(id.to_string(), settings);
            }
            (Some(id), None) => {
                self.projects.remove(&id.to_string());
            }
            (None, Some(settings)) => self.defaults = settings,
            (None, None) => return Err("Informe os ajustes do Advisor ou um projeto para voltar ao padrão.".to_string()),
        }
        Ok(self)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn auto() -> AdvisorSettings {
        AdvisorSettings { mode: AdvisorMode::Auto, ..AdvisorSettings::default() }
    }

    #[test]
    fn default_is_off_and_cheap() {
        let settings = AdvisorSettings::default();
        assert_eq!(settings.mode, AdvisorMode::Off);
        assert_eq!(settings.light_tier, ModelTier::Basic);
    }

    #[test]
    fn project_without_override_inherits_the_app_default() {
        let config = AdvisorConfig::default().with_settings(None, Some(auto())).unwrap();
        assert_eq!(config.settings_for(7).mode, AdvisorMode::Auto);
    }

    #[test]
    fn project_override_wins_and_can_be_cleared() {
        let config = AdvisorConfig::default()
            .with_settings(Some(7), Some(auto()))
            .unwrap();
        assert_eq!(config.settings_for(7).mode, AdvisorMode::Auto);
        assert_eq!(config.settings_for(8).mode, AdvisorMode::Off);
        let cleared = config.with_settings(Some(7), None).unwrap();
        assert_eq!(cleared.settings_for(7).mode, AdvisorMode::Off);
    }

    #[test]
    fn consult_limit_outside_range_is_rejected() {
        for bad in [0, MAX_CONSULTS_PER_STEP_LIMIT + 1] {
            let settings = AdvisorSettings { max_consults_per_step: bad, ..AdvisorSettings::default() };
            assert!(AdvisorConfig::default().with_settings(None, Some(settings)).is_err(), "{bad}");
        }
    }

    #[test]
    fn clearing_the_app_default_without_settings_is_an_error() {
        assert!(AdvisorConfig::default().with_settings(None, None).is_err());
    }

    #[test]
    fn partial_json_fills_missing_fields_with_defaults() {
        let config: AdvisorConfig = serde_json::from_str(r#"{"defaults":{"mode":"ask"}}"#).unwrap();
        assert_eq!(config.defaults.mode, AdvisorMode::Ask);
        assert!(config.defaults.review);
    }
}
