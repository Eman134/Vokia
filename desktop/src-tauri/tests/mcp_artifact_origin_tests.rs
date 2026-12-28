use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use crate::db::NewEphemeralRoom;
use crate::events::Agent;
use crate::session_key::SessionKey;
use crate::state::AppState;

// Falhas cobertas: protótipo sem registro de quem o criou (o pedido feito nele iria para o #geral), update de outra
// thread ou card roubando a origem, e thread avulsa herdando o card que o mesmo agente roda em paralelo.

fn room(world: &World, project_id: i64) -> String {
    let draft: NewEphemeralRoom =
        serde_json::from_value(json!({ "kind": "chat", "title": "Conversa", "projectId": project_id })).expect("rascunho");
    world.db().create_ephemeral_room(&draft).expect("sala").id
}

fn run_on_card(world: &World, project_id: i64, agent: &str, item_id: &str) {
    let key = SessionKey { project_id, agent: Agent::from_stored(agent).expect("agente") };
    world.app.state::<AppState>().flow.lock().unwrap().running.insert(key, item_id.to_string());
}

fn accepted(world: &World, who: &Caller, tool: &str, arguments: Value) -> Value {
    let outcome = world.call(who, tool, arguments);
    assert!(!outcome.is_error, "{tool}: {}", outcome.text);
    serde_json::from_str(&outcome.text).expect("artefato")
}

fn command(world: &World, who: &Caller, name: &str, arguments: Value) -> Value {
    let outcome = world.command(who, name, arguments);
    assert!(!outcome.is_error, "{name}: {}", outcome.text);
    serde_json::from_str(&outcome.text).expect("artefato")
}

fn new_document(title: &str) -> Value {
    json!({ "op": "create", "kind": "documento", "title": title })
}

#[test]
fn artefato_criado_em_thread_avulsa_guarda_a_sala_mesmo_apos_update_de_outra() {
    let world = world();
    let project = world.project("a");
    let origin = room(&world, project);
    let other = room(&world, project);
    let argo = world.agent_in_room("argo", "Argo", project, &origin);
    let flint = world.agent_in_room("flint", "Flint", project, &other);
    let card = world.create(&world.leader(project), "Card paralelo");
    run_on_card(&world, project, "argo", &card);

    let by_tool = accepted(&world, &argo, "artifact", new_document("Pela tool"));
    let by_command = command(&world, &argo, "create_artifact", json!({ "kind": "documento", "title": "Pelo comando" }));

    for created in [&by_tool, &by_command] {
        assert_eq!(created["originRoomId"], origin.as_str(), "{created}");
        assert!(created.get("itemId").is_none(), "card paralelo não é a origem: {created}");
        let updated = accepted(&world, &flint, "artifact", json!({ "op": "update", "id": created["id"], "body": "novo" }));
        assert_eq!(updated["originRoomId"], origin.as_str(), "{updated}");
        let read = command(&world, &flint, "get_artifact", json!({ "id": created["id"] }));
        assert_eq!(read["originRoomId"], origin.as_str(), "{read}");
    }
}

#[test]
fn artefato_criado_durante_um_card_guarda_o_card_de_nascimento() {
    let world = world();
    let project = world.project("a");
    let leader = world.leader(project);
    let first = world.create(&leader, "Primeiro");
    let second = world.create(&leader, "Segundo");
    let argo = world.agent("argo", "Argo", project);
    run_on_card(&world, project, "argo", &first);

    let by_tool = accepted(&world, &argo, "artifact", new_document("Pela tool"));
    let by_command = command(&world, &argo, "create_artifact", json!({ "kind": "documento", "title": "Pelo comando" }));
    run_on_card(&world, project, "argo", &second);

    for created in [&by_tool, &by_command] {
        assert_eq!(created["itemId"], first.as_str(), "{created}");
        assert!(created.get("originRoomId").is_none(), "{created}");
        let updated = accepted(&world, &argo, "artifact", json!({ "op": "update", "id": created["id"], "body": "novo" }));
        assert_eq!(updated["itemId"], first.as_str(), "{updated}");
    }
}

#[test]
fn origem_informada_pelo_chamador_e_ignorada() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    let created = command(
        &world,
        &argo,
        "create_artifact",
        json!({ "kind": "documento", "title": "Forjado", "originRoomId": "eph-alheia", "itemId": "T1" }),
    );

    assert!(created.get("originRoomId").is_none() && created.get("itemId").is_none(), "{created}");
}

#[test]
fn listagem_expoe_a_sala_de_origem_sem_abrir_cada_documento() {
    let world = world();
    let project = world.project("a");
    let origin = room(&world, project);
    let argo = world.agent_in_room("argo", "Argo", project, &origin);
    let leader = world.leader(project);
    let from_room = accepted(&world, &argo, "artifact", new_document("Da sala"));
    let without_room = command(&world, &leader, "create_artifact", json!({ "kind": "documento", "title": "Sem sala" }));

    let listed = command(&world, &leader, "list_artifacts", json!({ "projectId": project }));
    let summary = |id: &Value| {
        listed.as_array().expect("lista").iter().find(|entry| entry["id"] == *id).expect("resumo").clone()
    };

    assert_eq!(summary(&from_room["id"])["originRoomId"], origin.as_str(), "{listed}");
    assert!(summary(&without_room["id"]).get("originRoomId").is_none(), "{listed}");
}
