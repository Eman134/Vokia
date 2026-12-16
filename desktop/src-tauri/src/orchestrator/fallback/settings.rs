use super::model::{LlmFallbackSetting, LlmTarget};
use crate::db::DbState;
use crate::db::SETTING_ACTIVE_LLM;
use crate::db::SETTING_LLM_FALLBACK;
use tauri::AppHandle;
use tauri::Manager;

pub fn load_global_active_llm(app: &AppHandle) -> Option<LlmTarget> {
    let db_state = app.state::<DbState>();
    let db = db_state.db()?;
    let settings = db.load_settings().ok()?;
    let raw = settings.get(SETTING_ACTIVE_LLM)?;
    serde_json::from_str::<LlmTarget>(raw).ok()
}

pub fn load_global_fallback(app: &AppHandle) -> Vec<LlmTarget> {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return Vec::new();
    };
    let Ok(settings) = db.load_settings() else {
        return Vec::new();
    };
    let Some(raw) = settings.get(SETTING_LLM_FALLBACK) else {
        return Vec::new();
    };
    match serde_json::from_str::<LlmFallbackSetting>(raw) {
        Ok(LlmFallbackSetting::Config { enabled, chain, .. }) => {
            if enabled {
                chain
            } else {
                Vec::new()
            }
        }
        Ok(LlmFallbackSetting::List(chain)) => chain,
        Err(_) => Vec::new(),
    }
}
