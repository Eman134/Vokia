use serde_json::{json, Value};

use super::backlog_tests::{world, Caller, World};

fn list_pinned(world: &World, caller: &Caller) -> Vec<String> {
    let outcome = world.command(caller, "list_pinned_threads", json!({}));
    assert!(!outcome.is_error, "{}", outcome.text);
    serde_json::from_str(&outcome.text).expect("lista de chaves fixadas")
}

fn set_pinned(world: &World, caller: &Caller, arguments: Value) -> Result<Vec<String>, String> {
    let outcome = world.command(caller, "set_thread_pinned", arguments);
    if outcome.is_error {
        return Err(outcome.text);
    }
    Ok(serde_json::from_str(&outcome.text).expect("lista de chaves fixadas"))
}

#[test]
fn fixa_e_desafixa_threads_de_card_e_sala_via_dispatcher() {
    let world = world();
    let project = world.project("alpha");
    let leader = world.leader(project);

    assert!(list_pinned(&world, &leader).is_empty());

    let card_key = format!("thread:{project}:item-1");
    let room_key = "room:room-42".to_string();

    let after_card = set_pinned(&world, &leader, json!({ "key": card_key, "pinned": true }))
        .expect("fixar card thread");
    assert_eq!(after_card, vec![card_key.clone()]);

    let after_room = set_pinned(&world, &leader, json!({ "key": room_key, "pinned": true }))
        .expect("fixar sala");
    assert_eq!(after_room, vec![room_key.clone(), card_key.clone()]);

    let after_unpin = set_pinned(&world, &leader, json!({ "key": card_key, "pinned": false }))
        .expect("desafixar card thread");
    assert_eq!(after_unpin, vec![room_key.clone()]);

    let persisted = list_pinned(&world, &leader);
    assert_eq!(persisted, vec![room_key]);
}

#[test]
fn recusa_chave_invalida_ao_fixar_thread() {
    let world = world();
    let project = world.project("alpha");
    let leader = world.leader(project);

    assert!(set_pinned(&world, &leader, json!({ "key": "invalid-key", "pinned": true })).is_err());
    assert!(set_pinned(&world, &leader, json!({ "key": "thread:", "pinned": true })).is_err());
    assert!(set_pinned(&world, &leader, json!({ "key": "room:", "pinned": true })).is_err());
}
