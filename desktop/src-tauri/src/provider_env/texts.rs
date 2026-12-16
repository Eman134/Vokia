use crate::i18n::{self, Locale};

pub(super) fn text(locale: Locale, key: &str) -> String {
    i18n::text(locale, &format!("providerEnv.{key}")).to_string()
}

pub(super) fn format(locale: Locale, key: &str, args: &[(&str, &str)]) -> String {
    i18n::format(locale, &format!("providerEnv.{key}"), args)
}
