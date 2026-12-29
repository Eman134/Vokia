use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::json;
use tauri::Manager;

use super::catalog::BLOCKING_COMMANDS;
use super::{catalog, dispatch_for_project, list_commands_filtered, list_commands_for_locale, CommandPolicy};
use crate::commands::error::CommandError;
use crate::db::{Db, DbState, NewProject, ORIGIN_FOLDER};
use crate::events::Agent;
use crate::i18n::Locale;
use crate::mcp::support::build_app;

const APP_LANGUAGE_SETTING: &str = "app_language";
use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::orchestrator::command_consent::{COMMAND_CONFIRM_ALLOW, COMMAND_CONFIRM_DENY};
use crate::state::AppState;

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let dir = crate::test_dirs::temp_dir().join(format!(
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
fn sensitive_commands_require_user_confirmation_for_agents() {
    let dir = temp_dir("sensitive-confirm");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let db = db_state.require().unwrap();
    let project_id = create_project(db, "Sigma", "/tmp/sigma");
    let agent = Agent::argo();
    let confirmed_calls = [
        ("erase_all_data", json!({ "confirm": true })),
        ("delete_project", json!({ "id": project_id })),
        ("create_project", json!({ "input": { "name": "Novo", "symbol": "folder", "description": "", "origin": { "kind": "folder", "path": "/tmp/novo" } } })),
        ("set_setting", json!({ "key": "permission_grant", "value": "all" })),
        ("pty_spawn", json!({ "providerId": "shell" })),
    ];

    for (name, args) in confirmed_calls {
        assert!(
            catalog().iter().any(|c| c.name == name && c.policy == CommandPolicy::ConfirmByUser),
            "{name} deve exigir confirmação do usuário"
        );
        let result = tauri::async_runtime::block_on(dispatch_for_project(
            handle,
            Some(&agent),
            Some(project_id),
            None,
            name,
            args,
        ))
        .expect("comando registrado")
        .unwrap_or_else(|error| panic!("{name} deveria abrir decisão: {error}"));
        assert_eq!(result["status"], "awaiting_user_confirmation", "{name}");
    }
    assert!(
        db.list_projects().unwrap().iter().any(|p| p.id == project_id),
        "nenhum comando pode executar antes da confirmação"
    );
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
    let agent = Agent::argo();

    // Tentar acessar p2 quando vinculado a p1 deve falhar
    let cross = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(p1),
        None,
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
        None,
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
    // Responder retoma o agente; sem provedor escolhido a retomada falha antes de abrir qualquer processo.
    // A continuação do agente é coberta em mcp_command_confirmation_tests, com CLI falsa.
    let created = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        None,
        Some(project_id),
        None,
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
    let agent = Agent::argo();

    // 1. Chamada pelo agente abre cartão de decisão sem apagar o card
    let pending = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(project_id),
        None,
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
    .expect_err("sem CLI a retomada do agente falha depois de aplicar a resposta");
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
        None,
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
    .expect_err("sem CLI a retomada do agente falha depois de aplicar a resposta");
    let snap_after_allow = db.list_backlog(project_id).unwrap();
    assert!(
        !snap_after_allow.items.iter().any(|item| item.id == item_id),
        "aprovação do usuário deve executar a exclusão do card"
    );
}

#[test]
fn dispatcher_catalog_and_errors_respect_app_language() {
    for cmd in catalog() {
        for locale in [Locale::PtBr, Locale::EnUs] {
            assert!(
                !cmd.description(locale).trim().is_empty(),
                "missing description for {} in {:?}",
                cmd.name,
                locale
            );
            if cmd.policy != CommandPolicy::UiOnly {
                assert!(
                    !cmd.when_to_use(locale).trim().is_empty(),
                    "missing when_to_use for {} in {:?}",
                    cmd.name,
                    locale
                );
            }
        }
    }

    let pt_cmds = list_commands_for_locale(Some("artifacts"), Locale::PtBr);
    let en_cmds = list_commands_for_locale(Some("artifacts"), Locale::EnUs);
    let pt_create = pt_cmds.iter().find(|c| c["name"] == "create_artifact").unwrap();
    let en_create = en_cmds.iter().find(|c| c["name"] == "create_artifact").unwrap();
    assert!(pt_create["description"].as_str().unwrap().contains("Cria um artefato livre."));
    assert!(en_create["description"].as_str().unwrap().contains("Creates a free-form artifact."));
    assert!(pt_create["inputSchema"]["properties"]["body"]["description"]
        .as_str()
        .unwrap()
        .contains("template do tipo"));
    assert!(en_create["inputSchema"]["properties"]["body"]["description"]
        .as_str()
        .unwrap()
        .contains("uses the kind template"));

    let dir = temp_dir("dispatcher-i18n");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let db = db_state.require().unwrap();
    let p1 = create_project(db, "Alpha", "/tmp/alpha");
    let p2 = create_project(db, "Beta", "/tmp/beta");
    let agent = Agent::argo();

    db.save_setting(APP_LANGUAGE_SETTING, "en-US").unwrap();

    let ui_err = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(p1),
        None,
        "pick_folder",
        json!({}),
    ))
    .unwrap()
    .unwrap_err();
    assert!(ui_err.contains("UI-only command"), "{ui_err}");
    assert_eq!(CommandError::classify_message(ui_err).code, "UI_ONLY");

    let cross_err = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(p1),
        None,
        "list_backlog",
        json!({ "projectId": p2 }),
    ))
    .unwrap()
    .unwrap_err();
    assert!(cross_err.contains("Access denied"), "{cross_err}");
    assert_eq!(CommandError::classify_message(cross_err).code, "FORBIDDEN_PROJECT");

    let parse_err = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        None,
        Some(p1),
        None,
        "create_sprint",
        json!({ "projectId": p1 }),
    ))
    .unwrap()
    .unwrap_err();
    assert!(parse_err.starts_with("Invalid arguments:"), "{parse_err}");
    assert_eq!(CommandError::classify_message(parse_err).code, "INVALID_ARGS");

    let confirm_en = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(p1),
        None,
        "delete_backlog_item",
        json!({ "projectId": p1, "itemId": "missing" }),
    ))
    .unwrap()
    .unwrap();
    assert_eq!(
        confirm_en["message"],
        "Awaiting user confirmation on the decision card. Do not repeat the call: once the user answers, the result reaches you in a new message and you continue from there."
    );

    db.save_setting(APP_LANGUAGE_SETTING, "pt-BR").unwrap();
    let ui_pt = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(p1),
        None,
        "pick_folder",
        json!({}),
    ))
    .unwrap()
    .unwrap_err();
    assert!(ui_pt.contains("Comando exclusivo da interface gráfica"), "{ui_pt}");
    assert_eq!(CommandError::classify_message(ui_pt).code, "UI_ONLY");
}

#[test]
fn agent_roster_commands_require_confirmation_unless_bypass_mode() {
    let list = list_commands_filtered(Some("agents"));
    for cmd_name in [
        "create_agent",
        "update_agent",
        "delete_agent",
        "set_agent_instructions",
        "update_builtin_llm",
    ] {
        assert!(
            list.iter().any(|c| c["name"] == cmd_name),
            "{cmd_name} deve estar exposto no catálogo de agentes"
        );
        let meta = catalog()
            .iter()
            .find(|c| c.name == cmd_name)
            .expect("comando registrado");
        assert_eq!(meta.policy, CommandPolicy::ConfirmByUser);
    }

    let dir = temp_dir("agent-bypass");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let db = db_state.require().unwrap();
    let project_id = create_project(db, "Delta", "/tmp/delta");
    let created = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        None,
        Some(project_id),
        None,
        "create_backlog_item",
        json!({
            "projectId": project_id,
            "request": {
                "title": "Card bypass",
                "description": "Teste de bypass",
                "origin": "usuario"
            }
        }),
    ))
    .unwrap()
    .unwrap();
    let item_id = created["id"].as_str().unwrap().to_string();
    let agent = Agent::argo();

    // Em modo Bypass, ConfirmByUser executa diretamente sem abrir decisão
    handle
        .state::<AppState>()
        .permissions
        .set_mode(handle, crate::permissions::ExecutionOrigin::project(project_id), crate::permissions::ExecutionMode::Bypass)
        .unwrap();

    let result = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(project_id),
        None,
        "delete_backlog_item",
        json!({ "projectId": project_id, "itemId": item_id }),
    ))
    .unwrap()
    .unwrap();
    assert_ne!(result["status"], "awaiting_user_confirmation");

    let snap = db.list_backlog(project_id).unwrap();
    assert!(
        !snap.items.iter().any(|item| item.id == item_id),
        "em modo Bypass o comando ConfirmByUser deve executar imediatamente"
    );
}

#[test]
fn delete_workspace_file_asks_agents_and_deletes_only_files_inside_the_project() {
    let dir = temp_dir("delete-file");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let db = db_state.require().unwrap();
    let project_dir = temp_dir("delete-file-project");
    fs::write(project_dir.join("sobra.txt"), "x").unwrap();
    fs::write(project_dir.join("agente.txt"), "x").unwrap();
    fs::create_dir_all(project_dir.join("pasta")).unwrap();
    let project_id = create_project(db, "Delta", project_dir.to_str().unwrap());
    let call = |agent: Option<&Agent>, path: &str| {
        tauri::async_runtime::block_on(dispatch_for_project(
            handle,
            agent,
            Some(project_id),
            None,
            "delete_workspace_file",
            json!({ "projectId": project_id, "relativePath": path }),
        ))
        .expect("delete_workspace_file registrado")
    };

    let pending = call(Some(&Agent::argo()), "agente.txt").expect("agente abre decisão");
    assert_eq!(pending["status"], "awaiting_user_confirmation");
    assert!(project_dir.join("agente.txt").exists(), "agente não apaga sem aprovação");

    call(None, "sobra.txt").expect("usuário apaga direto");
    assert!(!project_dir.join("sobra.txt").exists());

    assert!(call(None, "pasta").is_err(), "pastas não são apagadas");
    assert!(call(None, "../fora.txt").is_err(), "caminho fora da raiz é recusado");
    assert!(project_dir.join("pasta").exists());
}

#[test]
fn comando_que_so_recebe_o_id_nao_alcanca_registro_de_outro_projeto() {
    let dir = temp_dir("owned-by-id");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let db = db_state.require().unwrap();
    let mine = create_project(db, "Alpha", "/tmp/alpha");
    let other = create_project(db, "Beta", "/tmp/beta");
    let agent = Agent::argo();
    let enqueue = |project| db.enqueue_queued_request(project, &agent, "pedido", None, None, &[], false, None).unwrap().id;
    let (own_id, foreign_id) = (enqueue(mine), enqueue(other));
    let call = |name: &str, args| {
        tauri::async_runtime::block_on(dispatch_for_project(handle, Some(&agent), Some(mine), None, name, args)).unwrap()
    };

    for (name, args) in [
        ("update_queued_request", json!({ "id": foreign_id, "text": "trocado" })),
        ("move_queued_request", json!({ "id": foreign_id, "direction": "up" })),
        ("remove_queued_request", json!({ "id": foreign_id })),
    ] {
        let error = call(name, args).expect_err(name);
        assert_eq!(CommandError::classify_message(error).code, "FORBIDDEN_PROJECT", "{name}");
    }
    let queued = db.list_queued_requests().unwrap();
    assert!(queued.iter().any(|request| request.id == foreign_id && request.text == "pedido"), "nada mudou no outro projeto");
    assert_eq!(call("remove_queued_request", json!({ "id": own_id })).unwrap(), json!(true));
}

#[test]
fn gravacao_protegida_segue_o_modo_e_caminho_de_fora_sempre_pergunta() {
    let dir = temp_dir("guarded");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let db = db_state.require().unwrap();
    let root = temp_dir("guarded-project");
    let project_id = create_project(db, "Guarda", root.to_str().unwrap());
    let call = |mode: ExecutionMode, path: &str| {
        let origin = ExecutionOrigin::project(project_id);
        handle.state::<AppState>().permissions.set_mode(handle, origin, mode).unwrap();
        tauri::async_runtime::block_on(dispatch_for_project(
            handle,
            Some(&Agent::argo()),
            Some(project_id),
            None,
            "prototype_export",
            json!({ "projectId": project_id, "id": "inexistente", "dir": path }),
        ))
        .expect("prototype_export registrado")
    };

    let denied = call(ExecutionMode::Planning, "saida").expect_err("planejamento não grava");
    assert!(!denied.contains("inexistente"), "a recusa vem antes da execução: {denied}");
    assert_eq!(call(ExecutionMode::Manual, "saida").unwrap()["status"], "awaiting_user_confirmation");
    call(ExecutionMode::Auto, "saida").expect_err("no automático executa e falha pelo protótipo inexistente");
    assert_eq!(call(ExecutionMode::Auto, "../fora").unwrap()["status"], "awaiting_user_confirmation");
}

#[test]
fn agente_nao_grava_arquivo_do_projeto_pelo_dispatcher() {
    let dir = temp_dir("ui-only-write");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let root = temp_dir("ui-only-project");
    fs::write(root.join("a.txt"), "original").unwrap();
    let project_id = create_project(db_state.require().unwrap(), "Tela", root.to_str().unwrap());
    tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&Agent::argo()),
        Some(project_id),
        None,
        "write_workspace_file",
        json!({ "projectId": project_id, "relativePath": "a.txt", "content": "trocado" }),
    ))
    .expect("comando registrado")
    .expect_err("só a tela grava");
    assert_eq!(fs::read_to_string(root.join("a.txt")).unwrap(), "original");
    let open_pr = catalog().iter().find(|command| command.name == "open_card_pr").unwrap();
    assert_eq!(open_pr.policy, CommandPolicy::ConfirmByUser);
}

#[test]
fn comandos_demorados_existem_no_catalogo() {
    for name in BLOCKING_COMMANDS {
        assert!(catalog().iter().any(|command| command.name == *name), "{name} não está no catálogo");
    }
}

#[test]
fn nenhum_comando_ui_only_tem_rota_executavel() {
    let dir = temp_dir("ui-only-no-route");
    let app = build_app(&dir);
    let handle = app.handle();
    for cmd in catalog().iter().filter(|c| c.policy == CommandPolicy::UiOnly) {
        let outcome = tauri::async_runtime::block_on(super::dispatch::run_inner(
            handle,
            None,
            None,
            None,
            cmd.name,
            json!({}),
        ));
        assert!(
            matches!(outcome, Err(super::dispatch::DispatchError::UnknownCommand(_))),
            "comando UiOnly '{}' não pode ter rota executável no dispatcher",
            cmd.name
        );
    }
}

#[test]
fn set_ephemeral_room_error_respeita_bound_project_id() {
    let dir = temp_dir("ephemeral-room-scope");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let db = db_state.require().unwrap();
    let p1 = create_project(db, "Proj1", "/tmp/proj1");
    let p2 = create_project(db, "Proj2", "/tmp/proj2");
    let make_room = |title: &str, project_id: Option<i64>| {
        db.create_ephemeral_room(&crate::db::NewEphemeralRoom {
            kind: "team".to_string(),
            title: title.to_string(),
            project_id,
            members: Vec::new(),
            instructions: String::new(),
            auto_cleanup_hours: None,
            is_temporary: true,
            provider_id: None,
            model: None,
            reasoning_effort: None,
        })
        .unwrap()
    };
    let room_p1 = make_room("R1", Some(p1));
    let room_p2 = make_room("R2", Some(p2));
    let room_global = make_room("RG", None);
    let agent = Agent::argo();

    let denied_other = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(p1),
        None,
        "set_ephemeral_room_error",
        json!({ "roomId": room_p2.id, "message": "erro" }),
    ))
    .expect("comando registrado");
    assert!(denied_other.is_err(), "sala de outro projeto deve ser recusada");

    let denied_global = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(p1),
        None,
        "set_ephemeral_room_error",
        json!({ "roomId": room_global.id, "message": "erro" }),
    ))
    .expect("comando registrado");
    assert!(denied_global.is_err(), "sala sem projeto deve ser recusada para agente vinculado");

    let allowed = tauri::async_runtime::block_on(dispatch_for_project(
        handle,
        Some(&agent),
        Some(p1),
        None,
        "set_ephemeral_room_error",
        json!({ "roomId": room_p1.id, "message": "ok" }),
    ))
    .expect("comando registrado");
    assert!(allowed.is_ok(), "sala do mesmo projeto deve ser permitida: {:?}", allowed.err());
}
