use super::{extract_message_refs, referenced_block};
use crate::i18n::Locale;

#[test]
fn extract_message_refs_parses_timestamp_and_id() {
    let refs = extract_message_refs("Veja msg-1734130000000-42 e também #msg-1734130000999.");
    assert_eq!(refs.len(), 2);
    assert_eq!(
        refs[0],
        ("msg-1734130000000-42".to_string(), 1734130000000, Some(42))
    );
    assert_eq!(
        refs[1],
        ("msg-1734130000999".to_string(), 1734130000999, None)
    );
}

#[test]
fn extract_message_refs_reads_the_short_format_copied_by_the_ui() {
    let refs = extract_message_refs("Veja msg-my10d6cs, msg-container e `msg-my10d6cs`");
    assert_eq!(
        refs,
        vec![("msg-my10d6cs".to_string(), 1798083290476, None)]
    );
}

#[test]
fn extract_message_refs_survives_prefix_before_accent_or_end() {
    assert!(extract_message_refs("msg-é msg-").is_empty());
}

#[test]
fn referenced_block_is_localized() {
    let en = referenced_block(Locale::EnUs, "msg-1-2", "argo", "user", 1, "hello");
    assert_eq!(
        en,
        "[Referenced message msg-1-2 · from: argo · to: user · time: 1]\nhello"
    );
    let pt = referenced_block(Locale::PtBr, "msg-1-2", "argo", "user", 1, "oi");
    assert_eq!(
        pt,
        "[Mensagem referenciada msg-1-2 · de: argo · para: user · time: 1]\noi"
    );
}
