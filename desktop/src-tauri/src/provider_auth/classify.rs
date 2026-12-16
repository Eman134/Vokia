use super::model::DiagnosticClassification;
use super::texts::{format, text};
use crate::i18n::Locale;
use crate::provider_env::redact_registered_secrets;
use crate::providers::ProviderAuthDiagnosticRules;

pub const CATEGORY_INCOMPATIBLE: &str = "incompatible";
pub const CATEGORY_FORBIDDEN: &str = "forbidden_403";
pub const CATEGORY_UNAUTHORIZED: &str = "unauthorized_401";
pub const CATEGORY_OTHER: &str = "other";

fn matches_any(lower: &str, patterns: &[String], builtin: &[&str]) -> bool {
    patterns
        .iter()
        .any(|p| lower.contains(&p.to_ascii_lowercase()))
        || builtin.iter().any(|p| lower.contains(p))
}

fn classification(category: &str, message: String) -> DiagnosticClassification {
    DiagnosticClassification {
        category: category.to_string(),
        message,
    }
}

pub fn classify_auth_diagnostic_error(
    locale: Locale,
    raw_output: &str,
    rules: Option<&ProviderAuthDiagnosticRules>,
) -> DiagnosticClassification {
    let clean = redact_registered_secrets(raw_output);
    let lower = clean.to_ascii_lowercase();
    let default_rules = ProviderAuthDiagnosticRules::default();
    let r = rules.unwrap_or(&default_rules);

    if matches_any(
        &lower,
        &r.incompatible_patterns,
        &["settings.json", "schema version", "newer version"],
    ) {
        let first_line = clean
            .lines()
            .next()
            .map(str::to_string)
            .unwrap_or_else(|| text(locale, "checkInstalledVersion"));
        return classification(
            CATEGORY_INCOMPATIBLE,
            format(locale, "incompatible", &[("detail", &first_line)]),
        );
    }
    if matches_any(&lower, &r.forbidden_403_patterns, &["403", "forbidden"]) {
        let hint = r
            .forbidden_403_hint
            .clone()
            .unwrap_or_else(|| text(locale, "forbidden"));
        return classification(CATEGORY_FORBIDDEN, hint);
    }
    if matches_any(
        &lower,
        &r.unauthorized_401_patterns,
        &["401", "unauthorized"],
    ) {
        let hint = r
            .unauthorized_401_hint
            .clone()
            .unwrap_or_else(|| text(locale, "unauthorized"));
        return classification(CATEGORY_UNAUTHORIZED, hint);
    }
    classification(CATEGORY_OTHER, clean.trim().to_string())
}
