use super::should_notify;

#[test]
fn notifica_apenas_quando_fora_de_foco_habilitado_e_inedito() {
    assert!(should_notify(false, true, false));
    assert!(!should_notify(true, true, false));
    assert!(!should_notify(false, false, false));
    assert!(!should_notify(false, true, true));
}
