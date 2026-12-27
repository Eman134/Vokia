use std::time::Duration;

const EVENT_SETTLE: Duration = Duration::from_millis(200);

#[test]
fn todo_comando_do_dominio_artifacts_responde_a_dispatch_e_recusa_argumentos_vazios() {
    use crate::commands::dispatcher::{dispatch, list_commands};

    let world = world();
    let commands = list_commands();
    let artifact_cmds: Vec<_> = commands
        .iter()
        .filter(|cmd| cmd["domain"] == "artifacts")
        .collect();

    assert_eq!(
        artifact_cmds.len(),
        37,
        "devem existir 37 comandos no domínio artifacts"
    );
    for expected in [
        "update_item_plan",
        "import_plan",
        "import_artifact_link",
        "refresh_artifact_link",
        "triage_artifact",
        "get_artifact_triage_access",
        "list_artifact_versions",
        "save_artifact_version",
        "restore_artifact_version",
        "duplicate_artifact",
        "prototype_read_layers",
        "prototype_find_layers",
        "prototype_edit_layers",
        "prototype_put_frame",
        "prototype_delete_frame",
        "prototype_patch_frame",
        "prototype_undo_turn",
        "prototype_turns",
        "prototype_comment",
        "prototype_put_asset",
        "prototype_export",
        "prototype_export_zip",
        "prototype_import_zip",
        "prototype_inspect_frame",
    ] {
        assert!(
            artifact_cmds.iter().any(|cmd| cmd["name"] == expected),
            "{expected} deveria estar exposto no domínio artifacts"
        );
    }
    for ui_only in ["save_plan_markdown", "pick_plan_file", "import_artifact_file", "prototype_submit_inspection", "pick_prototype_zip_target", "pick_prototype_zip"] {
        assert!(
            !artifact_cmds.iter().any(|cmd| cmd["name"] == ui_only),
            "{ui_only} abre diálogo nativo e não pode ser exposto"
        );
    }

    for cmd in &artifact_cmds {
        let name = cmd["name"].as_str().expect("nome do comando");
        let result =
            tauri::async_runtime::block_on(dispatch(world.app.handle(), None, name, json!({})));

        if name == "get_artifact_triage_access" {
            // Sem parâmetros; a resposta depende dos provedores instalados na máquina.
            assert!(result.is_some(), "{name} deve ser reconhecido pelo dispatcher");
        } else if name == "list_artifact_kinds" {
            let inner = result.expect("list_artifact_kinds deve ser reconhecido pelo dispatcher");
            assert!(
                inner.is_ok(),
                "list_artifact_kinds não exige argumentos extras: {inner:?}"
            );
        } else {
            let inner = result.unwrap_or_else(|| {
                panic!("comando {name} deveria ser reconhecido pelo dispatcher, mas retornou None")
            });
            match inner {
                Err(err) => {
                    assert!(
                        err.contains("Argumentos inválidos"),
                        "esperava erro de parse de argumentos para {name}, obteve: {err}"
                    );
                }
                Ok(val) => {
                    panic!("esperava erro de argumentos para {name}, mas obteve sucesso: {val:?}");
                }
            }
        }
    }
}

#[test]
fn camel_case_project_id_e_campos_sao_aceitos_e_snake_case_falha() {
    use crate::commands::dispatcher::dispatch;

    let world = world();
    let project = world.project("proj_camel");

    let res_list_ok = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "list_artifacts",
        json!({ "projectId": project }),
    ))
    .expect("list_artifacts reconhecido");
    assert!(res_list_ok.is_ok(), "projectId camelCase deve ser aceito: {res_list_ok:?}");

    let res_list_err = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "list_artifacts",
        json!({ "project_id": project }),
    ))
    .expect("list_artifacts reconhecido");
    match res_list_err {
        Err(err) => {
            assert!(
                err.contains("projectId"),
                "deve acusar campo faltante projectId: {err}"
            );
        }
        Ok(val) => panic!("esperava erro para snake_case, mas sucedeu: {val:?}"),
    }

    let res_create_ok = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "create_artifact",
        json!({
            "projectId": project,
            "kind": "checklist",
            "title": "Checklist CamelCase",
            "summary": "Resumo"
        }),
    ))
    .expect("create_artifact reconhecido");
    assert!(res_create_ok.is_ok(), "create_artifact camelCase deve passar: {res_create_ok:?}");
    let val = res_create_ok.unwrap();
    assert_eq!(val["id"], "checklist-1");

    let res_create_err = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "create_artifact",
        json!({
            "project_id": project,
            "kind": "checklist",
            "title": "Checklist SnakeCase"
        }),
    ))
    .expect("create_artifact reconhecido");
    match res_create_err {
        Err(err) => {
            assert!(
                err.contains("projectId"),
                "deve acusar campo faltante projectId: {err}"
            );
        }
        Ok(val) => panic!("esperava erro para snake_case, mas sucedeu: {val:?}"),
    }
}

#[test]
fn escrita_via_comando_emite_evento_artifacts_changed() {
    use crate::commands::dispatcher::dispatch;

    let world = world();
    let project = world.project("proj_events");

    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let sink = events.clone();
    world.app.handle().listen(EVENT_NAME, move |event| {
        if let Ok(val) = serde_json::from_str::<Value>(event.payload()) {
            if val["type"] == json!("artifacts-changed") {
                sink.lock().unwrap().push(val);
            }
        }
    });

    let res_create = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "create_artifact",
        json!({
            "projectId": project,
            "kind": "checklist",
            "title": "Checklist do Evento"
        }),
    ))
    .expect("create_artifact")
    .expect("create_artifact ok");
    assert_eq!(res_create["id"], "checklist-1");

    let res_update = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "update_artifact",
        json!({
            "projectId": project,
            "id": "checklist-1",
            "title": "Checklist Editado"
        }),
    ))
    .expect("update_artifact")
    .expect("update_artifact ok");
    assert_eq!(res_update["title"], "Checklist Editado");

    let res_check = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "set_artifact_check",
        json!({
            "projectId": project,
            "id": "checklist-1",
            "index": 0,
            "done": true
        }),
    ))
    .expect("set_artifact_check")
    .expect("set_artifact_check ok");
    assert_eq!(res_check["id"], "checklist-1");

    let res_del = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "delete_artifact",
        json!({
            "projectId": project,
            "id": "checklist-1"
        }),
    ))
    .expect("delete_artifact")
    .expect("delete_artifact ok");
    assert_eq!(res_del, Value::Null);

    std::thread::sleep(EVENT_SETTLE);

    let received = events.lock().unwrap().clone();
    assert_eq!(
        received.len(),
        4,
        "todas as 4 operações de escrita devem emitir artifacts-changed: {received:?}"
    );
    for evt in &received {
        assert_eq!(evt["type"], "artifacts-changed");
        assert_eq!(evt["projectId"], project);
    }
}

#[test]
fn tool_mcp_artifact_escritas_emitem_evento_artifacts_changed() {
    let world = world();
    let project = world.project("proj_mcp_events");
    let argo = world.agent("argo", "Argo", project);

    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let sink = events.clone();
    world.app.handle().listen(EVENT_NAME, move |event| {
        if let Ok(val) = serde_json::from_str::<Value>(event.payload()) {
            if val["type"] == json!("artifacts-changed") {
                sink.lock().unwrap().push(val);
            }
        }
    });

    let create_outcome = world.call(
        &argo,
        "artifact",
        json!({
            "op": "create",
            "kind": "checklist",
            "title": "Checklist MCP Evento"
        }),
    );
    assert!(!create_outcome.is_error, "erro: {}", create_outcome.text);

    let update_outcome = world.call(
        &argo,
        "artifact",
        json!({
            "op": "update",
            "id": "checklist-1",
            "title": "Checklist MCP Atualizado"
        }),
    );
    assert!(!update_outcome.is_error, "erro: {}", update_outcome.text);

    let check_outcome = world.call(
        &argo,
        "artifact",
        json!({
            "op": "check",
            "id": "checklist-1",
            "index": 0,
            "done": true
        }),
    );
    assert!(!check_outcome.is_error, "erro: {}", check_outcome.text);

    std::thread::sleep(EVENT_SETTLE);

    let received = events.lock().unwrap().clone();
    assert_eq!(
        received.len(),
        3,
        "create, update e check via tool MCP artifact devem emitir artifacts-changed: {received:?}"
    );
    for evt in &received {
        assert_eq!(evt["type"], "artifacts-changed");
        assert_eq!(evt["projectId"], project);
    }
}

#[test]
fn tool_mcp_artifact_com_op_create_usa_binding_project_id_e_grava_autor_binding_agent() {
    let world = world();
    let project_a = world.project("proj_a");
    let project_b = world.project("proj_b");

    let axiom_a = world.agent("Argo", "Argo", project_a);
    let vexa_b = world.agent("Lumen", "Lumen", project_b);

    let outcome_a = world.call(
        &axiom_a,
        "artifact",
        json!({
            "op": "create",
            "kind": "checklist",
            "title": "Checklist do Argo"
        }),
    );
    assert!(!outcome_a.is_error, "erro: {}", outcome_a.text);
    let doc_a: Value = serde_json::from_str(&outcome_a.text).unwrap();
    assert_eq!(doc_a["id"], "checklist-1");
    assert_eq!(doc_a["author"], "argo");

    let outcome_b = world.call(
        &vexa_b,
        "artifact",
        json!({
            "op": "create",
            "kind": "checklist",
            "title": "Checklist da Lumen"
        }),
    );
    assert!(!outcome_b.is_error, "erro: {}", outcome_b.text);
    let doc_b: Value = serde_json::from_str(&outcome_b.text).unwrap();
    assert_eq!(doc_b["id"], "checklist-1");
    assert_eq!(doc_b["author"], "lumen");

    let doc_db_a = match world.db().get_artifact(project_a, "checklist-1").unwrap() {
        crate::db::ArtifactDetail::Document(doc) => doc,
        other => panic!("esperava Document, obteve {other:?}"),
    };
    assert_eq!(doc_db_a.title, "Checklist do Argo");
    assert_eq!(doc_db_a.author.as_deref(), Some("argo"));

    let doc_db_b = match world.db().get_artifact(project_b, "checklist-1").unwrap() {
        crate::db::ArtifactDetail::Document(doc) => doc,
        other => panic!("esperava Document, obteve {other:?}"),
    };
    assert_eq!(doc_db_b.title, "Checklist da Lumen");
    assert_eq!(doc_db_b.author.as_deref(), Some("lumen"));

    let read_a = world.call(
        &axiom_a,
        "artifact",
        json!({
            "op": "read",
            "id": "checklist-1"
        }),
    );
    assert!(!read_a.is_error);
    let read_val_a: Value = serde_json::from_str(&read_a.text).unwrap();
    assert_eq!(read_val_a["title"], "Checklist do Argo");
    assert_eq!(read_val_a["author"], "argo");
}

#[test]
fn recusas_de_erro_db_error_sao_tratadas_com_refusal_claro_e_nao_system_failure() {
    let world = world();
    let project = world.project("proj_refusals");
    let argo = world.agent("argo", "Argo", project);

    let outcome_op = world.call(
        &argo,
        "artifact",
        json!({
            "op": "desconhecida"
        }),
    );
    assert!(outcome_op.is_error);
    assert!(
        outcome_op.text.contains("Operação de artefato desconhecida"),
        "mensagem: {}",
        outcome_op.text
    );
    assert!(
        !outcome_op.text.contains("Falha interna do sistema"),
        "não pode ser SYSTEM_FAILURE"
    );

    let outcome_missing_id = world.call(
        &argo,
        "artifact",
        json!({
            "op": "read"
        }),
    );
    assert!(outcome_missing_id.is_error);
    assert!(
        outcome_missing_id.text.contains("exige o campo 'id'"),
        "mensagem: {}",
        outcome_missing_id.text
    );
    assert!(
        !outcome_missing_id.text.contains("Falha interna do sistema"),
        "não pode ser SYSTEM_FAILURE"
    );

    let outcome_kind = world.call(
        &argo,
        "artifact",
        json!({
            "op": "create",
            "kind": "tipo_inexistente",
            "title": "Título Válido"
        }),
    );
    assert!(outcome_kind.is_error);
    assert!(
        outcome_kind.text.contains("Tipo de artefato desconhecido"),
        "mensagem: {}",
        outcome_kind.text
    );
    assert!(
        !outcome_kind.text.contains("Falha interna do sistema"),
        "não pode ser SYSTEM_FAILURE"
    );

    let outcome_title = world.call(
        &argo,
        "artifact",
        json!({
            "op": "create",
            "kind": "checklist",
            "title": "   "
        }),
    );
    assert!(outcome_title.is_error);
    assert!(
        outcome_title.text.contains("O título do artefato não pode ficar vazio"),
        "mensagem: {}",
        outcome_title.text
    );
    assert!(
        !outcome_title.text.contains("Falha interna do sistema"),
        "não pode ser SYSTEM_FAILURE"
    );

    let outcome_not_found = world.call(
        &argo,
        "artifact",
        json!({
            "op": "read",
            "id": "checklist-999"
        }),
    );
    assert!(outcome_not_found.is_error);
    assert!(
        outcome_not_found.text.contains("O artefato checklist-999 não existe"),
        "mensagem: {}",
        outcome_not_found.text
    );
    assert!(
        !outcome_not_found.text.contains("Falha interna do sistema"),
        "não pode ser SYSTEM_FAILURE"
    );

    let create_ok = world.call(
        &argo,
        "artifact",
        json!({
            "op": "create",
            "kind": "checklist",
            "title": "Checklist Base"
        }),
    );
    assert!(!create_ok.is_error);

    let outcome_conflict = world.call(
        &argo,
        "artifact",
        json!({
            "op": "update",
            "id": "checklist-1",
            "title": "Novo Titulo",
            "expected_updated_at": 1
        }),
    );
    assert!(outcome_conflict.is_error);
    assert!(
        outcome_conflict.text.contains("foi alterado depois da sua leitura"),
        "mensagem: {}",
        outcome_conflict.text
    );
    assert!(
        !outcome_conflict.text.contains("Falha interna do sistema"),
        "não pode ser SYSTEM_FAILURE"
    );

    let outcome_index = world.call(
        &argo,
        "artifact",
        json!({
            "op": "check",
            "id": "checklist-1",
            "index": 999,
            "done": true
        }),
    );
    assert!(outcome_index.is_error);
    assert!(
        outcome_index.text.contains("não tem o item de checklist de índice 999"),
        "mensagem: {}",
        outcome_index.text
    );
    assert!(
        !outcome_index.text.contains("Falha interna do sistema"),
        "não pode ser SYSTEM_FAILURE"
    );

    let card_id = world.create(&argo, "Card do Plano");
    let save_plan_outcome = world.call(
        &argo,
        "save_item_plan",
        linked_plan_arguments(&card_id),
    );
    assert!(!save_plan_outcome.is_error, "erro: {}", save_plan_outcome.text);

    let plan_id = format!("plano-{card_id}");
    let outcome_readonly = world.call(
        &argo,
        "artifact",
        json!({
            "op": "update",
            "id": plan_id,
            "title": "Tentativa de editar plano"
        }),
    );
    assert!(outcome_readonly.is_error);
    assert!(
        outcome_readonly.text.contains("não pode ser alterado aqui"),
        "mensagem: {}",
        outcome_readonly.text
    );
    assert!(
        !outcome_readonly.text.contains("Falha interna do sistema"),
        "não pode ser SYSTEM_FAILURE"
    );
}

#[test]
fn delete_artifact_de_plano_pelo_dispatcher_apaga_em_cascata_emite_evento_e_nao_deixa_etapas() {
    use crate::commands::dispatcher::dispatch;
    use crate::db::{ItemPlanInput, NewCard};

    let world = world();
    let project = world.project("proj_plan_delete");
    let db = world.db();
    let item_id = db
        .create_card(
            project,
            &NewCard {
                title: "Login".to_string(),
                description: None,
                origin: "usuario".to_string(),
                links: Vec::new(),
            },
        )
        .expect("card")
        .id;
    db.save_item_plan(
        project,
        &item_id,
        &serde_json::from_value::<ItemPlanInput>(json!({
            "state": "vinculado",
            "proposal": "Resumo
#lote 1|Base|Base pronta|Criar tabela
#lote 2|Tela|Tela pronta",
            "plan": { "id": item_id, "name": "Plano", "meta": "proposta aceita" },
            "agent": "argo"
        }))
        .expect("entrada do plano"),
    )
    .expect("plano aceito");
    let plan_id = format!("plano-{item_id}");
    let stage_prefix = format!("{plan_id}.");
    assert!(db.list_backlog(project).unwrap().items.iter().any(|item| item.id.starts_with(&stage_prefix)));

    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let sink = events.clone();
    world.app.handle().listen(EVENT_NAME, move |event| {
        if let Ok(val) = serde_json::from_str::<Value>(event.payload()) {
            if val["type"] == json!("artifacts-changed") {
                sink.lock().unwrap().push(val);
            }
        }
    });

    let deleted = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "delete_artifact",
        json!({ "projectId": project, "id": plan_id }),
    ))
    .expect("delete_artifact reconhecido")
    .expect("delete_artifact de plano deveria funcionar");
    assert_eq!(deleted, Value::Null);

    assert!(db.list_artifacts(project).unwrap().is_empty());
    let backlog = db.list_backlog(project).unwrap();
    assert_eq!(backlog.items.len(), 1);
    assert_eq!(backlog.items[0].id, item_id);
    assert!(backlog.plans.is_empty());
    std::thread::sleep(EVENT_SETTLE);
    assert_eq!(events.lock().unwrap().len(), 1);

    let again = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "delete_artifact",
        json!({ "projectId": project, "id": plan_id }),
    ))
    .expect("delete_artifact reconhecido");
    assert!(again.is_err(), "excluir plano já removido deve falhar: {again:?}");
    std::thread::sleep(EVENT_SETTLE);
    assert_eq!(events.lock().unwrap().len(), 1, "falha não emite evento");
}

const LEGACY_NODE_PROTOTYPE: &str = r#"{"schemaVersion":1,"tokens":{"radius":10,"gap":14,"theme":"light"},"frames":[{"id":"frame-main","title":"Tela Principal","width":460,"height":360,"x":0,"y":0,"revision":1,"rootIds":["hero-box","cta-primary"],"nodes":{"hero-box":{"type":"element","tag":"section","name":"Cabeçalho","style":{"padding":"16px"},"children":["hero-title"]},"hero-title":{"type":"element","tag":"h2","name":"Título","text":"Novo protótipo","style":{}},"cta-primary":{"type":"element","tag":"button","name":"Botão Principal","text":"Ação principal","style":{}}}}]}"#;
const RAW_HTML_BODY: &str = "<!DOCTYPE html><html><body><h1>Antes e depois</h1><button>Expandir</button></body></html>";

#[test]
fn prototipo_com_html_cru_no_body_vira_frame_e_aceita_edicao_por_put_frame() {
    use crate::commands::dispatcher::dispatch;

    let world = world();
    let project = world.project("proj_proto_html");
    let created = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "create_artifact",
        json!({ "projectId": project, "kind": "prototipo", "title": "Antes e depois", "body": RAW_HTML_BODY }),
    ))
    .expect("create_artifact reconhecido")
    .expect("HTML cru deveria ser aceito");
    let id = created["id"].as_str().expect("id").to_string();

    let stored: serde_json::Value = serde_json::from_str(created["body"].as_str().expect("body")).expect("body vira JSON de frames");
    assert_eq!(stored["frames"][0]["html"], RAW_HTML_BODY);
    assert_eq!(stored["frames"][0]["title"], "Antes e depois");

    let read = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "prototype_read_layers",
        json!({ "projectId": project, "id": id }),
    ))
    .expect("prototype_read_layers reconhecido")
    .expect("leitura deveria funcionar");
    assert!(read["tree"].as_str().unwrap_or("").contains("Expandir"), "{read}");

    let updated = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "prototype_put_frame",
        json!({ "projectId": project, "id": id, "frameId": "frame-main", "title": "Antes e depois", "html": "<h1>Depois</h1>" }),
    ))
    .expect("prototype_put_frame reconhecido")
    .expect("put_frame deveria funcionar");
    assert!(updated["body"].as_str().unwrap_or("").contains("Depois"));
}

#[test]
fn prototipo_sem_body_nasce_com_frame_html_e_atualizar_com_html_cru_tambem_normaliza() {
    use crate::commands::dispatcher::dispatch;

    let world = world();
    let project = world.project("proj_proto_template");
    let created = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "create_artifact",
        json!({ "projectId": project, "kind": "prototipo", "title": "Vazio" }),
    ))
    .expect("create_artifact reconhecido")
    .expect("criação sem body");
    let id = created["id"].as_str().expect("id").to_string();
    let template: serde_json::Value = serde_json::from_str(created["body"].as_str().expect("body")).expect("JSON");
    assert!(template["frames"][0]["html"].as_str().unwrap_or("").contains("<h1>"), "o template precisa trazer html");

    let updated = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "update_artifact",
        json!({ "projectId": project, "id": id, "body": RAW_HTML_BODY }),
    ))
    .expect("update_artifact reconhecido")
    .expect("update com HTML cru");
    let stored: serde_json::Value = serde_json::from_str(updated["body"].as_str().expect("body")).expect("JSON");
    assert_eq!(stored["frames"][0]["html"], RAW_HTML_BODY);
}

#[test]
fn prototipo_cria_le_busca_edita_por_layer_id_e_salva_versao_anterior() {
    use crate::commands::dispatcher::dispatch;

    let world = world();
    let project = world.project("proj_proto_e2e");

    let created = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "create_artifact",
        json!({
            "projectId": project,
            "kind": "prototipo",
            "title": "Checkout Redesign",
            "author": "designer",
            "body": LEGACY_NODE_PROTOTYPE
        }),
    ))
    .expect("create_artifact reconhecido")
    .expect("create_artifact prototipo deveria funcionar");
    let id = created["id"].as_str().expect("id do prototipo").to_string();

    let read = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "prototype_read_layers",
        json!({ "projectId": project, "id": id }),
    ))
    .expect("prototype_read_layers reconhecido")
    .expect("leitura deveria funcionar");
    assert!(read["tree"].as_str().unwrap_or("").contains("#cta-primary"));

    let found = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "prototype_find_layers",
        json!({ "projectId": project, "id": id, "frameId": "frame-main", "tag": "button" }),
    ))
    .expect("prototype_find_layers reconhecido")
    .expect("busca deveria funcionar");
    assert_eq!(found.as_array().map(|a| a.len()), Some(1));
    assert_eq!(found[0]["layerId"], json!("cta-primary"));

    let edited = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "prototype_edit_layers",
        json!({
            "projectId": project,
            "id": id,
            "frameId": "frame-main",
            "author": "designer",
            "operations": [
                { "op": "set_text", "layerId": "cta-primary", "text": "Assinar Pro" },
                { "op": "set_styles", "layerId": "cta-primary", "styles": { "background": "#2f9e5b" } }
            ]
        }),
    ))
    .expect("prototype_edit_layers reconhecido")
    .expect("edicao por layerId deveria funcionar");
    assert!(edited["body"].as_str().unwrap_or("").contains("Assinar Pro"));

    let versions = tauri::async_runtime::block_on(dispatch(
        world.app.handle(),
        None,
        "list_artifact_versions",
        json!({ "projectId": project, "id": id }),
    ))
    .expect("list_artifact_versions reconhecido")
    .expect("versoes deveriam listar");
    assert_eq!(versions.as_array().map(|a| a.len()), Some(1));
}
