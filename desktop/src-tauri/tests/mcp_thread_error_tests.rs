// Falhas cobertas: erro da thread fora do banco, dispensa que não apaga o aviso, comandos ausentes do commands/call e
// limpar a conversa deixando o aviso antigo.
use serde_json::{json, Value};

use super::backlog_tests::{world, Caller, World};
use super::support::{run, send, Request};
use crate::db::NewEphemeralRoom;

const FAILURE: &str = "A sessão da CLI foi encerrada.";

fn command(world: &World, who: &Caller, name: &str, arguments: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/call", "params": { "name": name, "arguments": arguments } });
    let reply = run(send(world.port, &Request::post(world.port, &who.token, body)));
    assert_eq!(reply.status, 200, "{}", reply.body);
    let json = reply.json();
    assert_ne!(json["result"]["isError"], true, "{}", reply.body);
    let text = json["result"]["content"][0]["text"].as_str().unwrap_or("null");
    serde_json::from_str(text).unwrap_or(Value::Null)
}

fn room(world: &World, project_id: i64) -> String {
    let draft: NewEphemeralRoom = serde_json::from_value(json!({
        "kind": "chat",
        "title": "Assunto",
        "projectId": project_id
    }))
    .unwrap();
    world.db().create_ephemeral_room(&draft).unwrap().id
}

#[test]
fn erro_da_thread_e_gravado_listado_e_dispensado() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let id = room(&world, project);

    command(&world, &argo, "set_ephemeral_room_error", json!({ "roomId": id, "message": FAILURE }));
    let listed = command(&world, &argo, "list_ephemeral_room_errors", json!({}));
    assert_eq!(listed, json!([{ "roomId": id, "message": FAILURE }]));

    command(&world, &argo, "set_ephemeral_room_error", json!({ "roomId": id }));
    assert_eq!(command(&world, &argo, "list_ephemeral_room_errors", json!({})), json!([]));

    command(&world, &argo, "set_ephemeral_room_error", json!({ "roomId": id, "message": FAILURE }));
    world.db().clear_ephemeral_messages(&id).unwrap();
    assert_eq!(command(&world, &argo, "list_ephemeral_room_errors", json!({})), json!([]));
}
