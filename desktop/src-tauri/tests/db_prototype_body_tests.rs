use super::ensure_prototype_body_is_visual;

#[test]
fn rejeita_markdown_cru_no_prototipo() {
    assert!(ensure_prototype_body_is_visual("# Inventário de telas\n\n| Tela | Fonte |").is_err());
    assert!(ensure_prototype_body_is_visual("").is_ok());
    assert!(ensure_prototype_body_is_visual("<!DOCTYPE html><html><body><h1>Tela</h1></body></html>").is_ok());
    assert!(ensure_prototype_body_is_visual(r#"{"schemaVersion":2,"frames":[]}"#).is_ok());
}
