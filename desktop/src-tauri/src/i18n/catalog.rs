use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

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

    pub fn tag(self) -> &'static str {
        match self {
            Locale::PtBr => "pt-BR",
            Locale::EnUs => "en-US",
        }
    }
}

pub(super) type Catalog = HashMap<String, String>;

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

pub(super) fn entries(locale: Locale) -> &'static Catalog {
    static PT_BR: OnceLock<Catalog> = OnceLock::new();
    static EN_US: OnceLock<Catalog> = OnceLock::new();
    match locale {
        Locale::PtBr => PT_BR.get_or_init(|| parse_catalog(PT_BR_JSON, "pt-BR")),
        Locale::EnUs => EN_US.get_or_init(|| parse_catalog(EN_US_JSON, "en-US")),
    }
}

/// Retorna o texto localizado do catálogo externo para a chave pontuada (ex.: `"prompts.groundingRule"`).
pub fn text(locale: Locale, key: &str) -> &'static str {
    match entries(locale).get(key) {
        Some(found) => found.as_str(),
        None => missing_key(locale, key),
    }
}

fn missing_key(locale: Locale, key: &str) -> &'static str {
    if cfg!(test) {
        panic!("chave i18n ausente para {locale:?}: {key}");
    }
    entries(Locale::PtBr)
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
