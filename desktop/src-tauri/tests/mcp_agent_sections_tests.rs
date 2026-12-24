use serde_json::{json, Value};

use super::backlog_tests::{world, Caller, World};
use super::support::{run, send, Request};

const VOKIA_SECTION_ID: &str = "time-padrao";
const VOKIA_SECTION_NAME: &str = "Vokia";
const BUILTIN_AGENTS: [&str; 2] = ["ember", "advisor"];

fn command(world: &World, who: &Caller, name: &str, arguments: Value) -> (bool, String) {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/call", "params": { "name": name, "arguments": arguments } });
    let reply = run(send(world.port, &Request::post(world.port, &who.token, body)));
    let json = reply.json();
    let text = json["result"]["content"][0]["text"].as_str().expect("texto").to_string();
    (json["result"]["isError"].as_bool() == Some(true), text)
}

fn state_of(world: &World, who: &Caller, name: &str, arguments: Value) -> Value {
    let (is_error, text) = command(world, who, name, arguments);
    assert!(!is_error, "{text}");
    serde_json::from_str(&text).expect("JSON do resultado")
}

fn assert_builtins_in_vokia_team(state: &Value) {
    let team = state["sections"]
        .as_array()
        .expect("sections")
        .iter()
        .find(|section| section["id"] == VOKIA_SECTION_ID)
        .expect("Vokia presente");
    assert_eq!(team["name"], VOKIA_SECTION_NAME);
    for agent in BUILTIN_AGENTS {
        assert_eq!(state["assignments"][agent], VOKIA_SECTION_ID, "{state}");
    }
}

#[test]
fn ember_e_advisor_ficam_no_vokia_team_por_qualquer_comando_de_secoes() {
    let world = world();
    let project = world.project("secoes");
    let agent = world.agent("argo", "Argo", project);

    assert_builtins_in_vokia_team(&state_of(&world, &agent, "get_agent_sections", json!({})));

    for builtin in BUILTIN_AGENTS {
        for section in [json!("Backend"), Value::Null] {
            let (is_error, text) = command(&world, &agent, "assign_agent_section", json!({ "agent": builtin, "section": section }));
            assert!(is_error, "{builtin} não pode sair do Vokia: {text}");
        }
    }

    let saved = state_of(
        &world,
        &agent,
        "save_agent_sections",
        json!({
            "sections": [{ "id": "backend", "name": "Backend", "collapsed": false }, { "id": VOKIA_SECTION_ID, "name": "Outro nome", "collapsed": true }],
            "assignments": { "ember": "backend", "argo": "backend" },
        }),
    );
    assert_builtins_in_vokia_team(&saved);
    assert_eq!(saved["assignments"]["argo"], "backend");

    let removed = state_of(&world, &agent, "save_agent_sections", json!({ "sections": [], "assignments": {} }));
    assert_builtins_in_vokia_team(&removed);
    assert_builtins_in_vokia_team(&state_of(&world, &agent, "get_agent_sections", json!({})));
}
