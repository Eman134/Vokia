use super::texts::{format, text};
use crate::i18n::Locale;

pub const RESERVED_ENV_VARS: &[&str] = &[
    "PATH",
    "HOME",
    "USERPROFILE",
    "NO_PROXY",
    "VOKIA_URL",
    "VOKIA_TOKEN",
    "VOKIA_CLI",
    "VOKIA_MCP_TOKEN",
    "VOKIA_LOCALE",
];

pub enum NameProblem {
    Empty,
    Reserved(String),
    BadFormat(String),
}

impl NameProblem {
    pub fn message(&self, locale: Locale) -> String {
        match self {
            Self::Empty => text(locale, "nameEmpty"),
            Self::Reserved(key) => format(locale, "nameReserved", &[("key", key)]),
            Self::BadFormat(key) => format(locale, "nameBadFormat", &[("key", key)]),
        }
    }
}

pub fn check_env_var_name(raw_key: &str) -> Result<String, NameProblem> {
    let key = raw_key.trim();
    let Some(first) = key.chars().next() else {
        return Err(NameProblem::Empty);
    };
    if RESERVED_ENV_VARS.contains(&key.to_ascii_uppercase().as_str()) {
        return Err(NameProblem::Reserved(key.to_string()));
    }
    let shape_ok = (first.is_ascii_alphabetic() || first == '_')
        && key
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || ch == '_');
    if !shape_ok {
        return Err(NameProblem::BadFormat(key.to_string()));
    }
    Ok(key.to_string())
}

pub fn validate_env_var_name(locale: Locale, raw_key: &str) -> Result<String, String> {
    check_env_var_name(raw_key).map_err(|problem| problem.message(locale))
}
