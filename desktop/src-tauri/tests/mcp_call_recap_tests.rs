use serde_json::{json, Value};

use super::backlog_tests::{world, World};
use crate::db::NewEphemeralRoom;

// Falhas cobertas: recap publicado em nome de outro agente, em canal, card ou conversa livre de outro projeto,
// recap sem pedidos e fala com "-->" encerrando o marcador antes da hora.

fn recap(speech: &str) -> Value {
    json!({
        "startedAt": 1_000, "endedAt": 61_000,
        "requests": [{ "text": speech, "sentAt": 2_000, "status": "done", "outcome": "Botão azul" }],
    })
}

fn history(world: &World, project: i64) -> Vec<Value> {
    let events = world.db().load_history(project).expect("histórico");
    events.iter().map(|event| serde_json::to_value(event).expect("evento serializável")).collect()
}

fn room(world: &World, project_id: Option<i64>) -> String {
    let draft: NewEphemeralRoom =
        serde_json::from_value(json!({ "kind": "chat", "title": "Conversa", "projectId": project_id })).expect("rascunho");
    world.db().create_ephemeral_room(&draft).expect("sala").id
}

#[test]
fn recap_entra_na_conversa_da_chamada_em_nome_de_quem_chama() {
    let world = world();
    let project = world.project("a");
    let leader = world.leader(project);
    let card = world.create(&leader, "Ajustar login");
    let members = ["argo".to_string(), "lumen".to_string()];
    let channel = world.db().create_channel(project, "dev", &members).expect("canal").id;

    for scope in [json!({}), json!({ "channelId": channel }), json!({ "itemId": card })] {
        let mut arguments = json!({ "agent": "lumen", "projectId": project, "recap": recap("deixa azul --> agora") });
        arguments.as_object_mut().unwrap().extend(scope.as_object().unwrap().clone());
        let outcome = world.command(&leader, "post_call_recap", arguments);
        assert!(!outcome.is_error, "{}", outcome.text);

        let events = history(&world, project);
        let message = events.last().expect("mensagem do recap");
        assert_eq!(message["from"], "argo", "o agente só publica em nome próprio");
        assert_eq!(message["to"], "user");
        assert_eq!(message["itemId"], scope.get("itemId").cloned().unwrap_or(Value::Null));
        let expected_channel = if scope.get("itemId").is_some() { Value::Null } else { scope.get("channelId").cloned().unwrap_or(json!(0)) };
        assert_eq!(message["channelId"], expected_channel);
        let text = message["text"].as_str().unwrap();
        let payload = text.split_once("<!-- vokia:call-recap:").unwrap().1;
        assert_eq!(payload.matches("-->").count(), 1, "a fala não pode fechar o marcador: {payload}");
        let parsed: Value = serde_json::from_str(payload.trim_end_matches(" -->")).expect("recap legível");
        assert_eq!(parsed["requests"][0]["text"], "deixa azul --> agora");
    }
}

#[test]
fn recap_fora_do_projeto_ou_sem_pedidos_e_recusado() {
    let world = world();
    let a = world.project("a");
    let b = world.project("b");
    let leader = world.leader(a);
    let foreign_card = world.create(&world.leader(b), "Card de B");
    let members = ["argo".to_string(), "lumen".to_string()];
    let foreign_channel = world.db().create_channel(b, "dev", &members).expect("canal").id;
    let foreign_room = room(&world, Some(b));

    for scope in [
        json!({ "channelId": foreign_channel }),
        json!({ "roomId": foreign_room }),
        json!({ "itemId": format!("{foreign_card}-inexistente") }),
        json!({ "projectId": b }),
    ] {
        let mut arguments = json!({ "agent": "argo", "recap": recap("oi") });
        arguments.as_object_mut().unwrap().extend(scope.as_object().unwrap().clone());
        assert!(world.command(&leader, "post_call_recap", arguments).is_error, "deveria recusar {scope}");
    }
    let empty = json!({ "agent": "argo", "recap": { "startedAt": 1, "endedAt": 2, "requests": [] } });
    assert!(world.command(&leader, "post_call_recap", empty).is_error);
    assert!(history(&world, b).is_empty());
    assert!(world.db().list_ephemeral_messages(&foreign_room, 10).unwrap().is_empty());
}

#[test]
fn recap_da_conversa_livre_fica_nela() {
    let world = world();
    let project = world.project("a");
    let leader = world.leader(project);
    let own = room(&world, Some(project));
    let outcome = world.command(&leader, "post_call_recap", json!({ "agent": "argo", "roomId": own, "recap": recap("oi") }));
    assert!(!outcome.is_error, "{}", outcome.text);

    let messages = world.db().list_ephemeral_messages(&own, 10).unwrap();
    assert_eq!(messages.len(), 1);
    assert_eq!(messages[0].from_agent, "argo");
    assert!(messages[0].text.contains("vokia:call-recap:"));
    assert!(history(&world, project).is_empty());
}
