use super::{catalog, format, resolve_locale, Locale};
use std::collections::BTreeSet;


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
    let base = catalog::entries(base_locale);
    let base_keys: BTreeSet<&str> = base.keys().map(String::as_str).collect();

    for &locale in Locale::ALL {
        if locale == base_locale {
            continue;
        }
        let current = catalog::entries(locale);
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
