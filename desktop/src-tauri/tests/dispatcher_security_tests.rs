use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::json;
use tauri::Manager;

use super::{dispatch_for_project, list_commands_filtered};
use crate::db::{Db, DbState, NewProject, ORIGIN_FOLDER};
use crate::events::Agent;
use crate::mcp::support::build_app;
use crate::orchestrator::command_consent::{COMMAND_CONFIRM_ALLOW, COMMAND_CONFIRM_DENY};
use crate::state::AppState;

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "vokia-sec-{prefix}-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn create_project(db: &Db, name: &str, path: &str) -> i64 {
    db.insert_project(&NewProject {
        name,
        symbol: "P",
        description: "",
        path,
        origin_kind: ORIGIN_FOLDER,
        origin_repo: None,
    })
    .unwrap()
    .id
}

#[test]
fn user_only_commands_are_hidden_and_blocked_for_agents() {
    let list = list_commands_filtered(None);
    for forbidden in [
        "erase_all_data",
        "delete_project",
        "save_provider",
        "set_provider_env",
        "set_permission_level",
        "delete_permission_rule",
        "set_setting",
        "answer_permission",
        "answer_decision",
        "dismiss_decision",
        "pty_spawn",
        "pty_list",
        "pty_load_workspace",
        "pty_restore_workspace",
        "pty_resume",
        "pty_save_workspace_state",
        "pty_set_session_title",
        "pty_write",
    ] {
        assert!(
            !list.iter().any(|c| c["name"] == forbidden),
            "{forbidden} não deve aparecer no catálogo exposto a agentes"
        );
    }

    let dir = temp_dir("user-only");
    let app = build_app(&dir);
    let handle = app.handle();
    let agent = Agent::axiom();
    let blocked_calls = [
        ("erase_all_data", json!({ "confirm": true })),
        ("delete_project", json!({ "id": 1 })),
        ("set_permission_level", json!({ "projectId": 1, "level": "liberado" })),
        ("delete_permission_rule", json!({ "projectId": 1, "tool": "Bash", "command": "ls" })),
        ("set_setting", json!({ "key": "permission_grant", "value": "all" })),
        ("answer_permission", json!({ "id": "p1", "allow": true, "always": true })),
        ("answer_decision", json!({ "id": 1, "answer": "Sim" })),
        ("dismiss_decision", json!({ "id": 1 })),
        ("pty_spawn", json!({ "providerId": "shell" })),
    ];

    for (name, args) in blocked_calls {
        let result = tauri::async_runtime::block_on(dispatch_for_project(
            handle,
            Some(&agent),
            Some(1),
            name,
            args,
        ))
        .expect("comando registrado");
        assert!(
            result.is_err(),
            "agente não pode executar comando UserOnly '{name}'"
        );
    }
}

#[test]
fn bound_project_id_blocks_cross_project_access_and_injects_default() {
    let dir = temp_dir("user-only");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let db = db_state.require().unwrap();
    let p1 = create_project(db, "Alpha", "/tmp/alpha");
    let p2 = create_project(db, "Beta", "/tmp/beta");
    let agent = Agent::axiom();

    // Tentar acessar p2 quando vinculado a p1 deve falhar
    let cross = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(p1),
        "list_backlog",
        json!({ "projectId": p2 }),
    ))
    .expect("list_backlog registrado");
    assert!(cross.is_err(), "acesso cross-project deve ser recusado");

    // Omitir projectId em comando de escopo injeta automaticamente bound_project_id (p1)
    let injected = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(p1),
        "list_backlog",
        json!({}),
    ))
    .expect("list_backlog registrado");
    assert!(
        injected.is_ok(),
        "projectId omitido deve usar bound_project_id: {:?}",
        injected.err()
    );
}

#[test]
fn confirm_by_user_opens_decision_and_executes_only_after_approval() {
    let dir = temp_dir("user-only");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let db = db_state.require().unwrap();
    let project_id = create_project(db, "Gamma", "/tmp/gamma");
    let created = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        None,
        Some(project_id),
        "create_backlog_item",
        json!({
            "projectId": project_id,
            "request": {
                "title": "Card temporário",
                "description": "Teste de confirmação",
                "origin": "usuario"
            }
        }),
    ))
    .expect("create_backlog_item registrado")
    .expect("criar card");
    let item_id = created["id"].as_str().expect("id do card").to_string();
    let agent = Agent::axiom();

    // 1. Chamada pelo agente abre cartão de decisão sem apagar o card
    let pending = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(project_id),
        "delete_backlog_item",
        json!({ "projectId": project_id, "itemId": item_id }),
    ))
    .expect("delete_backlog_item registrado")
    .expect("deve retornar status awaiting_user_confirmation");
    assert_eq!(pending["status"], "awaiting_user_confirmation");
    let decision_id = pending["decisionId"].as_u64().expect("decisionId numérico");

    // Card continua existindo antes da aprovação
    let snap = db.list_backlog(project_id).unwrap();
    assert!(snap.items.iter().any(|item| item.id == item_id));

    // 2. Recusar descarta sem apagar o card
    let state = handle.state::<AppState>();
    tauri::async_runtime::block_on(crate::orchestrator::answer_decision(
        handle,
        &state,
        decision_id,
        COMMAND_CONFIRM_DENY,
    ))
    .expect("responder recusa");
    let snap_after_deny = db.list_backlog(project_id).unwrap();
    assert!(
        snap_after_deny.items.iter().any(|item| item.id == item_id),
        "recusa não deve apagar o card"
    );

    // 3. Pedir novamente e aprovar executa a exclusão
    let pending2 = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(project_id),
        "delete_backlog_item",
        json!({ "projectId": project_id, "itemId": item_id }),
    ))
    .expect("delete_backlog_item registrado")
    .expect("deve abrir nova decisão");
    let decision_id_2 = pending2["decisionId"].as_u64().expect("decisionId numérico");
    tauri::async_runtime::block_on(crate::orchestrator::answer_decision(
        handle,
        &state,
        decision_id_2,
        COMMAND_CONFIRM_ALLOW,
    ))
    .expect("responder aprovação");
    let snap_after_allow = db.list_backlog(project_id).unwrap();
    assert!(
        !snap_after_allow.items.iter().any(|item| item.id == item_id),
        "aprovação do usuário deve executar a exclusão do card"
    );
}
