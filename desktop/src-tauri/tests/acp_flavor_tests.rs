use serde_json::json;
use super::load_opencode_global_instructions_from;

#[test]
fn load_opencode_global_instructions_respeita_precedencia_e_ignora_invalidos() {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let root = crate::test_dirs::temp_dir().join(format!("vokia-opencode-{nanos}"));
    let home = root.join("home");
    let xdg = root.join("xdg");
    let explicit = root.join("explicit.json");
    std::fs::create_dir_all(home.join(".config/opencode")).unwrap();
    std::fs::create_dir_all(xdg.join("opencode")).unwrap();

    std::fs::write(
        home.join(".config/opencode/opencode.json"),
        r#"{"instructions": ["home.md"]}"#,
    )
    .unwrap();
    std::fs::write(
        xdg.join("opencode/opencode.json"),
        r#"{"instructions": ["xdg.md"]}"#,
    )
    .unwrap();
    std::fs::write(&explicit, r#"{"instructions": ["explicit.md"]}"#).unwrap();

    assert_eq!(
        load_opencode_global_instructions_from(Some(&explicit), Some(&xdg), Some(&home)),
        Some(json!(["explicit.md"]))
    );
    assert_eq!(
        load_opencode_global_instructions_from(None, Some(&xdg), Some(&home)),
        Some(json!(["xdg.md"]))
    );
    assert_eq!(
        load_opencode_global_instructions_from(None, None, Some(&home)),
        Some(json!(["home.md"]))
    );

    let null_cfg = root.join("null.json");
    std::fs::write(&null_cfg, r#"{"instructions": null}"#).unwrap();
    assert_eq!(
        load_opencode_global_instructions_from(Some(&null_cfg), None, None),
        None
    );

    let invalid_cfg = root.join("invalid.json");
    std::fs::write(&invalid_cfg, "{broken").unwrap();
    assert_eq!(
        load_opencode_global_instructions_from(Some(&invalid_cfg), None, None),
        None
    );

    let _ = std::fs::remove_dir_all(&root);
}
