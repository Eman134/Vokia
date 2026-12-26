// Parte sem Tauri nem banco: o binário `vokia-cli` inclui este arquivo direto pelo caminho.
mod catalog;

pub use catalog::*;

use tauri::{AppHandle, Manager};

use crate::db::{Db, DbState};

/// Lê `app_language` das configurações no `Db` e resolve o `Locale`.
pub fn locale_from_db(db: &Db) -> Locale {
    let setting = db.app_language().ok().flatten();
    resolve_locale(setting.as_deref())
}

/// Lê `app_language` a partir do `AppHandle` (quando `DbState` estiver disponível).
pub fn locale_from_app(app: &AppHandle) -> Locale {
    app.try_state::<DbState>()
        .and_then(|state| state.require().ok().map(locale_from_db))
        .unwrap_or_default()
}

#[cfg(test)]
#[path = "../../tests/i18n_tests.rs"]
mod tests;
