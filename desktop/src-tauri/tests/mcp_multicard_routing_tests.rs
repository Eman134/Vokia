use serde_json::{json, Value};
use std::collections::VecDeque;
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use crate::agents::{replica_id, Agent};
use crate::db::{LayerDraft, PlacementDraft, TeamDraft};
use crate::session_key::SessionKey;
use crate::state::AppState;

const AGENT: &str = "lumen";

fn target(world: &World, who: &Caller, item: Option<&str>) -> (String, bool) {
    let outcome = world.command(who, "request_target", json!({ "projectId": who.project_id, "to": AGENT, "itemId": item }));
    assert!(!outcome.is_error, "{}", outcome.text);
    let value: Value = serde_json::from_str(&outcome.text).expect("json");
    (value["agent"].as_str().expect("agent").to_string(), value["busy"].as_bool().expect("busy"))
}

fn occupy(world: &World, project: i64, agent: &Agent, item: &str) {
    let state = world.app.state::<AppState>();
    let mut flow = state.flow.lock().unwrap();
    let key = SessionKey { project_id: project, agent: agent.clone() };
    flow.pending.insert(key.clone(), VecDeque::new());
    flow.running.insert(key, item.to_string());
}

fn allow_instances(world: &World, max_instances: i64) {
    let db = world.db();
    let team = db.save_team(&TeamDraft { id: None, name: "Time".to_string(), instructions: None }).expect("time");
    let layer = db
        .save_layer(&LayerDraft {
            id: None,
            name: "Implementação".to_string(),
            description: String::new(),
            kind: "implementar".to_string(),
            instructions: String::new(),
        })
        .expect("camada");
    db.place_agent(&PlacementDraft {
        agent_id: AGENT.to_string(),
        team_id: team.id,
        layer_id: layer.id,
        instructions: String::new(),
        max_instances,
        pos_x: None,
        pos_y: None,
        criteria: String::new(),
        max_worktrees: None,
    })
    .expect("posicionar o agente");
}

#[test]
fn cards_diferentes_do_mesmo_agente_vao_para_instancias_distintas_e_o_mesmo_card_volta_ao_dono() {
    let world = world();
    let project = world.project("multicard");
    let who = world.agent("argo", "Argo", project);
    allow_instances(&world, 3);
    let base = Agent::from_stored(AGENT).expect("agente");
    let second = replica_id(&base, 2);

    assert_eq!(target(&world, &who, Some("A")), (AGENT.to_string(), false), "com tudo livre o card A usa a instância base");
    occupy(&world, project, &base, "A");

    assert_eq!(target(&world, &who, Some("A")), (AGENT.to_string(), true), "novo pedido do card A entra na fila de quem já o executa");
    assert_eq!(target(&world, &who, Some("B")), (second.to_string(), false), "o card B não espera atrás do A: abre a réplica");
    occupy(&world, project, &second, "B");

    assert_eq!(target(&world, &who, Some("A")), (AGENT.to_string(), true));
    assert_eq!(target(&world, &who, Some("B")), (second.to_string(), true), "o card B continua na réplica dele");
}
