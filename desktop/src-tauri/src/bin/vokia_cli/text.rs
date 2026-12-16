use std::sync::OnceLock;

// Mesmo catálogo do app; o binário usa só parte dele.
#[allow(dead_code)]
#[path = "../../i18n/catalog.rs"]
mod catalog;

use catalog::Locale;

const ENV_LOCALE: &str = "VOKIA_LOCALE";

static LOCALE: OnceLock<Locale> = OnceLock::new();

// O app passa o idioma do usuário ao abrir o agente; fora dele vale o idioma do sistema.
pub(crate) fn init_locale() {
    let _ = LOCALE.set(catalog::resolve_locale(std::env::var(ENV_LOCALE).ok().as_deref()));
}

fn locale() -> Locale {
    LOCALE.get().copied().unwrap_or_default()
}

pub(crate) fn t(key: &str) -> String {
    catalog::text(locale(), key).to_string()
}

pub(crate) fn tf(key: &str, vars: &[(&str, &str)]) -> String {
    catalog::format(locale(), key, vars)
}
