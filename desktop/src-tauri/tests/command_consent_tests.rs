use super::{grant_session_approval, has_session_approval, raw_target_key};
use crate::state::AppState;
use serde_json::json;

#[test]
fn target_key_matches_flat_and_nested_input_shapes() {
    let flat = json!({ "id": 7, "description": "nis3" });
    let nested = json!({ "input": { "id": 7, "description": "nis3" } });
    let draft = json!({ "draft": { "name": "nis3" } });
    let other = json!({ "input": { "id": 8, "description": "other" } });

    assert_eq!(raw_target_key(&flat), Some("7".to_string()));
    assert_eq!(raw_target_key(&nested), Some("7".to_string()));
    assert_eq!(raw_target_key(&draft), Some("nis3".to_string()));
    assert_ne!(raw_target_key(&nested), raw_target_key(&other));
}

#[test]
fn session_approval_persists_across_retries_and_scopes_to_target() {
    let state = AppState::default();
    let flat = json!({ "id": 7, "description": "nis3" });
    let nested = json!({ "input": { "id": 7, "description": "nis3" } });
    let other_target = json!({ "input": { "id": 8, "description": "other" } });

    assert!(!has_session_approval(&state, 7, "update_project", &flat));
    grant_session_approval(&state, 7, "update_project", &flat);

    assert!(has_session_approval(&state, 7, "update_project", &nested));
    // Não deve ser consumido na primeira chamada: continua válido na sessão.
    assert!(has_session_approval(&state, 7, "update_project", &nested));
    assert!(!has_session_approval(&state, 7, "update_project", &other_target));
    assert!(!has_session_approval(&state, 7, "delete_project", &nested));
}
