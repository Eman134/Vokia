use serde::Deserialize;
use tauri::AppHandle;

use crate::orchestrator::economy::{self, EconomyLevel, EconomyStatus};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetEconomyLevelArgs {
    pub level: EconomyLevel,
}

pub(crate) fn get_economy_level_exec(app: &AppHandle) -> Result<EconomyStatus, String> {
    economy::status(app)
}

// Escolha manual: vale até o usuário mudar de novo e nunca é desfeita pela renovação da cota.
pub(crate) fn set_economy_level_exec(
    app: &AppHandle,
    args: SetEconomyLevelArgs,
) -> Result<EconomyStatus, String> {
    economy::apply_level(app, args.level, false)?;
    economy::status(app)
}

#[tauri::command]
pub fn get_economy_level(app: AppHandle) -> Result<EconomyStatus, String> {
    get_economy_level_exec(&app)
}

#[tauri::command]
pub fn set_economy_level(app: AppHandle, level: EconomyLevel) -> Result<EconomyStatus, String> {
    set_economy_level_exec(&app, SetEconomyLevelArgs { level })
}
