use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use crate::db::{Db, SETTING_ADVISOR_CONFIG};
use crate::providers::ModelTier;

const DEFAULT_MAX_CONSULTS_PER_STEP: u32 = 3;
const MAX_CONSULTS_PER_STEP_LIMIT: u32 = 10;
const DEFAULT_MAX_REVIEW_ROUNDS: u32 = 2;
const MAX_REVIEW_ROUNDS_LIMIT: u32 = 5;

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
    pub delegation_review: bool,
    pub review: bool,
    pub reevaluate: bool,
    pub handoff_qa: bool,
    pub light_tier: ModelTier,
    pub consult_tier: ModelTier,
    pub max_consults_per_step: u32,
    pub max_review_rounds: u32,
}

impl Default for AdvisorSettings {
    fn default() -> Self {
        Self {
            mode: AdvisorMode::Off,
            triage: true,
            delegation_review: true,
            review: true,
            reevaluate: true,
            handoff_qa: true,
            light_tier: ModelTier::Basic,
            consult_tier: ModelTier::Intermediate,
            max_consults_per_step: DEFAULT_MAX_CONSULTS_PER_STEP,
            max_review_rounds: DEFAULT_MAX_REVIEW_ROUNDS,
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
        if !(1..=MAX_REVIEW_ROUNDS_LIMIT).contains(&self.max_review_rounds) {
            return Err(format!(
                "O limite de rodadas de revisão do Advisor por delegação fica entre 1 e {MAX_REVIEW_ROUNDS_LIMIT}."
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
#[path = "../../tests/advisor_config_tests.rs"]
mod tests;
