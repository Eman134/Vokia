use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::db::{Db, DbState};

const PT_BR_JSON: &str = include_str!("../../locales/pt-BR.json");
const EN_US_JSON: &str = include_str!("../../locales/en-US.json");

/// Idiomas suportados no backend para textos no idioma do usuário (mensagens, prompts e descrições).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Locale {
    #[default]
    PtBr,
    EnUs,
}

impl Locale {
    /// Lista todos os idiomas suportados. Para adicionar um novo idioma, basta incluí-lo aqui,
    /// em `catalog` e em `from_tag`.
    pub const ALL: &'static [Locale] = &[Locale::PtBr, Locale::EnUs];

    /// Converte um código de idioma (ex.: `"en-US"`, `"pt_BR"`) para `Locale`.
    pub fn from_tag(raw: &str) -> Option<Self> {
        let lower = raw.trim().to_ascii_lowercase();
        if lower == "en" || lower.starts_with("en-") || lower.starts_with("en_") {
            Some(Locale::EnUs)
        } else if lower == "pt" || lower.starts_with("pt-") || lower.starts_with("pt_") {
            Some(Locale::PtBr)
        } else {
            None
        }
    }
}

type Catalog = HashMap<String, String>;

fn parse_catalog(raw: &str, locale_name: &str) -> Catalog {
    let root: Value = serde_json::from_str(raw)
        .unwrap_or_else(|err| panic!("falha ao ler catálogo i18n {locale_name}: {err}"));
    let mut out = HashMap::new();
    flatten_json("", &root, &mut out);
    out
}

fn flatten_json(prefix: &str, value: &Value, out: &mut Catalog) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let next = if prefix.is_empty() {
                    key.clone()
                } else {
                    format!("{prefix}.{key}")
                };
                flatten_json(&next, child, out);
            }
        }
        Value::String(text) => {
            out.insert(prefix.to_string(), text.clone());
        }
        other => panic!("valor i18n inválido na chave '{prefix}': esperado string ou objeto, veio {other}"),
    }
}

fn catalog(locale: Locale) -> &'static Catalog {
    static PT_BR: OnceLock<Catalog> = OnceLock::new();
    static EN_US: OnceLock<Catalog> = OnceLock::new();
    match locale {
        Locale::PtBr => PT_BR.get_or_init(|| parse_catalog(PT_BR_JSON, "pt-BR")),
        Locale::EnUs => EN_US.get_or_init(|| parse_catalog(EN_US_JSON, "en-US")),
    }
}

/// Retorna o texto localizado do catálogo externo para a chave pontuada (ex.: `"prompts.groundingRule"`).
pub fn text(locale: Locale, key: &str) -> &'static str {
    match catalog(locale).get(key) {
        Some(found) => found.as_str(),
        None => missing_key(locale, key),
    }
}

fn missing_key(locale: Locale, key: &str) -> &'static str {
    if cfg!(test) {
        panic!("chave i18n ausente para {locale:?}: {key}");
    }
    catalog(Locale::PtBr)
        .get(key)
        .map(String::as_str)
        .unwrap_or("")
}

/// Chave estática de um texto nos catálogos externos (`locales/pt-BR.json` e `locales/en-US.json`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextKey(pub &'static str);

impl TextKey {
    pub fn get(self, locale: Locale) -> &'static str {
        text(locale, self.0)
    }
}

/// Retorna o texto localizado substituindo placeholders `{nome}` em passagem única.
pub fn format(locale: Locale, key: &str, vars: &[(&str, &str)]) -> String {
    let template = text(locale, key);
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        out.push_str(&rest[..open]);
        let after_open = &rest[open + 1..];
        if let Some(close) = after_open.find('}') {
            let token = &after_open[..close];
            if let Some((_, val)) = vars.iter().find(|(name, _)| *name == token) {
                out.push_str(val);
                rest = &after_open[close + 1..];
                continue;
            }
        }
        out.push('{');
        rest = after_open;
    }
    out.push_str(rest);
    out
}

/// Verifica se `answer` corresponde ao texto da chave `key` em qualquer idioma suportado.
pub fn matches_any_locale(key: &str, answer: &str) -> bool {
    Locale::ALL.iter().any(|&locale| text(locale, key) == answer)
}

/// Retorna um campo localizado de comando do dispatcher (`description` ou `whenToUse`).
pub fn command_field(locale: Locale, command: &str, field: &str) -> &'static str {
    let key = format!("dispatcher.commands.{command}.{field}");
    text(locale, &key)
}

/// Resolve o `Locale` a partir do valor salvo em `app_language` (ou `None` / `"auto"`).
pub fn resolve_locale(setting: Option<&str>) -> Locale {
    let raw = setting.map(str::trim).unwrap_or("");
    if raw.is_empty() || raw.eq_ignore_ascii_case("auto") {
        return system_locale();
    }
    Locale::from_tag(raw).unwrap_or_default()
}

fn system_locale() -> Locale {
    for var in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(var) {
            if let Some(locale) = Locale::from_tag(&val) {
                return locale;
            }
        }
    }
    Locale::default()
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
    use std::collections::BTreeSet;

    use super::*;

    fn ident_placeholders(template: &str) -> BTreeSet<String> {
        let mut out = BTreeSet::new();
        let mut rest = template;
        while let Some(open) = rest.find('{') {
            let after_open = &rest[open + 1..];
            if let Some(close) = after_open.find('}') {
                let token = &after_open[..close];
                if !token.is_empty()
                    && token
                        .chars()
                        .all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
                {
                    out.insert(token.to_string());
                }
            }
            rest = after_open;
        }
        out
    }

    #[test]
    fn resolve_locale_handles_explicit_values() {
        assert_eq!(resolve_locale(Some("pt-BR")), Locale::PtBr);
        assert_eq!(resolve_locale(Some("pt")), Locale::PtBr);
        assert_eq!(resolve_locale(Some("en")), Locale::EnUs);
        assert_eq!(resolve_locale(Some("en-US")), Locale::EnUs);
        assert_eq!(resolve_locale(Some("en_US")), Locale::EnUs);
    }

    #[test]
    fn external_locale_catalogs_have_identical_keys_and_placeholders() {
        let base_locale = Locale::PtBr;
        let base = catalog(base_locale);
        let base_keys: BTreeSet<&str> = base.keys().map(String::as_str).collect();

        for &locale in Locale::ALL {
            if locale == base_locale {
                continue;
            }
            let current = catalog(locale);
            let current_keys: BTreeSet<&str> = current.keys().map(String::as_str).collect();
            assert_eq!(
                base_keys, current_keys,
                "chaves divergentes entre {base_locale:?} e {locale:?}"
            );
            for key in &base_keys {
                assert_eq!(
                    ident_placeholders(&base[*key]),
                    ident_placeholders(&current[*key]),
                    "placeholders divergentes na chave {key} para {locale:?}"
                );
            }
        }
    }

    #[test]
    fn format_replaces_placeholders_in_single_pass() {
        let formatted = format(
            Locale::EnUs,
            "prompts.userRequest",
            &[("request", "hello {request}")],
        );
        assert_eq!(formatted, "User request: hello {request}");
    }
}
