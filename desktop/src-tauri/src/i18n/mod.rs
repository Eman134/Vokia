use tauri::{AppHandle, Manager};

use crate::db::{Db, DbState};

/// Idiomas suportados no backend para mensagens voltadas ao usuário.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Locale {
    #[default]
    PtBr,
    EnUs,
}

/// Resolve o `Locale` a partir do valor salvo em `app_language` (ou `None` / `"auto"`).
pub fn resolve_locale(setting: Option<&str>) -> Locale {
    let raw = setting.map(str::trim).unwrap_or("");
    if raw.is_empty() || raw.eq_ignore_ascii_case("auto") {
        return system_locale();
    }
    let lower = raw.to_ascii_lowercase();
    if lower == "en" || lower.starts_with("en-") || lower.starts_with("en_") {
        Locale::EnUs
    } else {
        Locale::PtBr
    }
}

fn system_locale() -> Locale {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            let lower = val.trim().to_ascii_lowercase();
            if lower == "en" || lower.starts_with("en-") || lower.starts_with("en_") {
                return Locale::EnUs;
            }
            if lower.starts_with("pt") {
                return Locale::PtBr;
            }
        }
    }
    Locale::PtBr
}

/// Seleciona a string traduzida conforme o `Locale`.
pub fn tr<'a>(locale: Locale, pt: &'a str, en: &'a str) -> &'a str {
    match locale {
        Locale::PtBr => pt,
        Locale::EnUs => en,
    }
}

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
mod tests {
    use super::*;

    #[test]
    fn resolve_locale_handles_explicit_values() {
        assert_eq!(resolve_locale(Some("pt-BR")), Locale::PtBr);
        assert_eq!(resolve_locale(Some("pt")), Locale::PtBr);
        assert_eq!(resolve_locale(Some("en")), Locale::EnUs);
        assert_eq!(resolve_locale(Some("en-US")), Locale::EnUs);
        assert_eq!(resolve_locale(Some("en_US")), Locale::EnUs);
    }

    #[test]
    fn tr_selects_matching_language() {
        assert_eq!(tr(Locale::PtBr, "Olá", "Hello"), "Olá");
        assert_eq!(tr(Locale::EnUs, "Olá", "Hello"), "Hello");
    }
}
