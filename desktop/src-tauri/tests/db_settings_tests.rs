use super::{is_valid_setting, SETTING_DEFAULTS};

#[test]
fn preferencias_da_barra_de_acao_sao_aceitas_e_validadas() {
    assert!(is_valid_setting("actionbar_mode", "always-open"));
    assert!(is_valid_setting("actionbar_mode", "auto"));
    assert!(!is_valid_setting("actionbar_mode", "sempre"));
    assert!(is_valid_setting("actionbar_show_flame", "false"));
    assert!(is_valid_setting("actionbar_show_steps", "true"));
    assert!(is_valid_setting("prototype_help_dismissed", "true"));
    assert!(!is_valid_setting("prototype_help_dismissed", "sim"));
    assert!(is_valid_setting("balloon_duration_sec", "8"));
    assert!(!is_valid_setting("balloon_duration_sec", "2"));
    assert!(!is_valid_setting("balloon_duration_sec", "61"));
}

#[test]
fn atualizacao_automatica_de_provedores_vale_por_padrao_e_valida_os_valores() {
    assert!(SETTING_DEFAULTS.contains(&("provider_auto_update", "true")));
    assert!(is_valid_setting("provider_auto_update", "false"));
    assert!(!is_valid_setting("provider_auto_update", "maybe"));
    assert!(is_valid_setting("provider_auto_update_blocked", r#"["codex"]"#));
    assert!(!is_valid_setting("provider_auto_update_blocked", "codex"));
}
