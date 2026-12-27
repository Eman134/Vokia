use std::fs;

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use super::support::{run, send, Request};
use crate::agents::{Agent, AgentProfile, AgentRegistry};
use crate::db::{DbState, ImportStrategy};
use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::providers::ModelTier;
use crate::state::AppState;

// Falhas que o teste cobre: seguir o principal sem nível aceito sem erro; exigir nível de quem fixa o próprio modelo;
// elenco inicial sem nível; arquivo antigo recusado, ou completado com nível diferente do que já valia; pacote antigo
// importado sem nível.

fn call(world: &World, who: &Caller, name: &str, arguments: Value) -> (bool, String) {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/call", "params": { "name": name, "arguments": arguments } });
    let result = run(send(world.port, &Request::post(world.port, &who.token, body))).json()["result"].clone();
    let text = result["content"][0]["text"].as_str().unwrap_or_default().to_string();
    (result["isError"].as_bool().unwrap_or(false), text)
}

fn tier_in(text: &str) -> Value {
    serde_json::from_str::<Value>(text).unwrap_or_else(|_| panic!("perfil esperado: {text}"))["modelTier"].clone()
}

#[test]
fn agente_que_segue_o_principal_exige_nivel() {
    let world = world();
    let project = world.project("a");
    let who = world.agent("argo", "Argo", project);
    let handle = world.app.handle();
    handle
        .state::<AppState>()
        .permissions
        .set_mode(handle, ExecutionOrigin::project(project), ExecutionMode::Bypass)
        .expect("modo");
    let team = handle.state::<AgentRegistry>().team().expect("time");
    let role = team.profile(&Agent::argo()).expect("argo").role.clone();
    let draft = |extra: Value| {
        let mut draft = json!({ "name": "Lyra", "role": role, "avatar": "onix-negro", "cli": "", "model": "", "command": "" });
        draft.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        draft
    };
    let refused = |(failed, text): (bool, String)| assert!(failed && text.contains("modelTier"), "{text}");

    refused(call(&world, &who, "create_agent", json!({ "draft": draft(json!({})) })));
    refused(call(&world, &who, "create_agent", json!({ "draft": draft(json!({ "followDefaultLlm": true, "modelTier": null })) })));
    let (failed, text) = call(&world, &who, "create_agent", json!({ "draft": draft(json!({ "modelTier": "basic" })) }));
    assert!(!failed, "{text}");
    assert_eq!(tier_in(&text), "basic");
    let id = serde_json::from_str::<Value>(&text).unwrap()["id"].clone();

    refused(call(&world, &who, "update_agent", json!({ "id": id, "draft": draft(json!({})) })));
    let own = draft(json!({ "cli": "claude", "model": "opus", "followDefaultLlm": false }));
    let (failed, text) = call(&world, &who, "update_agent", json!({ "id": id, "draft": own }));
    assert!(!failed, "modelo próprio dispensa nível: {text}");

    refused(call(&world, &who, "update_builtin_llm", json!({ "agent": "ember", "followDefaultLlm": true })));
    let (failed, text) = call(&world, &who, "update_builtin_llm", json!({ "agent": "ember", "followDefaultLlm": true, "modelTier": "advanced" }));
    assert!(!failed, "{text}");
    assert_eq!(tier_in(&text), "advanced");
}

fn tier_of(profiles: &[AgentProfile], id: &str) -> Option<ModelTier> {
    profiles.iter().find(|profile| profile.id.as_str() == id).unwrap_or_else(|| panic!("{id} no time")).model_tier
}

#[test]
fn elenco_inicial_nasce_com_nivel_e_arquivo_antigo_e_completado() {
    let world = world();
    let dir = world.dir.join("elenco-antigo");
    fs::create_dir_all(&dir).unwrap();
    let seeded = AgentRegistry::load(&dir).team().expect("time inicial");
    assert!(seeded.profiles().iter().all(|profile| profile.model_tier.is_some()), "{:?}", seeded.profiles());

    let file = dir.join("agents.json");
    let mut old: Value = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    for agent in old["agents"].as_array_mut().unwrap() {
        agent["modelTier"] = Value::Null;
    }
    let vigil = old["agents"].as_array_mut().unwrap().iter_mut().find(|agent| agent["id"] == "vigil").unwrap();
    vigil["cli"] = json!("claude");
    vigil["model"] = json!("opus");
    vigil["followDefaultLlm"] = json!(false);
    old["builtinOverrides"] = json!({ "ember": { "followDefaultLlm": true } });

    for (primary, argo, lumen, ember) in [
        (Some(ModelTier::Basic), ModelTier::Basic, ModelTier::Basic, ModelTier::Basic),
        (None, ModelTier::Advanced, ModelTier::Intermediate, ModelTier::Intermediate),
    ] {
        fs::write(&file, old.to_string()).unwrap();
        AgentRegistry::load(&dir).backfill_tiers(primary).expect("completa os níveis");
        let reloaded = AgentRegistry::load(&dir).team().expect("arquivo regravado");
        let profiles = reloaded.profiles();
        assert_eq!(tier_of(profiles, "argo"), Some(argo));
        assert_eq!(tier_of(profiles, "lumen"), Some(lumen));
        assert_eq!(tier_of(profiles, "ember"), Some(ember));
        assert_eq!(tier_of(profiles, "vigil"), None, "quem fixa o próprio modelo não ganha nível");
    }
}

#[test]
fn pacote_antigo_sem_nivel_entra_com_o_intermediario() {
    let world = world();
    let project = world.project("a");
    let state = world.app.handle().state::<DbState>();
    let db = state.require().expect("banco");
    let bundle = |extra: Value| {
        let mut payload = json!({ "slug": "bia", "name": "Bia", "role": "QA" });
        payload.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        json!({ "schema": "vokia/agent@1", "payload": payload }).to_string()
    };
    let imported = |extra: Value| {
        db.apply_import_bundle(project, &bundle(extra), ImportStrategy::Overwrite).expect("importa");
        tier_of(&db.list_project_agents(project).expect("agentes"), "bia")
    };
    assert_eq!(imported(json!({})), Some(ModelTier::Intermediate));
    assert_eq!(imported(json!({ "modelTier": "advanced" })), Some(ModelTier::Advanced));
    assert_eq!(imported(json!({ "cli": "claude", "model": "opus", "followDefaultLlm": false })), None);
}
