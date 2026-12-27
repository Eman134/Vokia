use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use super::support::{run, send, Request};
use crate::agents::{Agent, AgentRegistry};
use crate::orchestrator::fallback::{resolve_candidates, LlmTarget};
use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::providers::{ModelTier, ProviderRegistry};
use crate::state::AppState;

// Falhas que o teste cobre: tierEfforts ignorado sem erro ao salvar; esforço inválido aceito; padrão do nível não chegar
// à CLI; padrão passar por cima do esforço escolhido; nível sem padrão herdar o de outro.

fn save(world: &World, who: &Caller, config: &Value) -> (bool, String) {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/call", "params": { "name": "save_provider", "arguments": { "config": config } } });
    let result = run(send(world.port, &Request::post(world.port, &who.token, body))).json()["result"].clone();
    let text = result["content"][0]["text"].as_str().unwrap_or_default().to_string();
    (result["isError"].as_bool().unwrap_or(false), text)
}

fn effort_args(world: &World, tier: ModelTier, chosen: Option<&str>) -> Vec<String> {
    let handle = world.app.handle();
    let agent = Agent::argo();
    let team = handle.state::<AgentRegistry>().team().expect("time");
    let mut profile = team.profile(&agent).expect("perfil").clone();
    profile.follow_default_llm = true;
    profile.model_tier = Some(tier);
    let active = LlmTarget {
        cli: "claude".to_string(),
        model_tier: None,
        model: None,
        reasoning_effort: chosen.map(str::to_string),
    };
    let providers = handle.state::<ProviderRegistry>();
    let first = resolve_candidates(&agent, &profile, &providers, &handle.state::<AppState>(), Some(&active), &[], None)
        .into_iter()
        .next()
        .expect("candidato");
    first.provider.resolve_effort_args(&first.model, first.reasoning_effort.as_deref())
}

#[test]
fn esforco_padrao_do_nivel_e_salvo_e_chega_a_cli() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let handle = world.app.handle();
    handle
        .state::<AppState>()
        .permissions
        .set_mode(handle, ExecutionOrigin::project(project), ExecutionMode::Bypass)
        .expect("modo");
    let claude = handle.state::<ProviderRegistry>().get("claude").expect("preset");
    let mut config = serde_json::to_value(claude).expect("json");
    config["tiers"] = json!({ "basic": "haiku", "intermediate": "sonnet", "advanced": "opus" });

    config["tierEfforts"] = json!({ "advanced": "não existe" });
    let (failed, text) = save(&world, &argo, &config);
    assert!(failed, "esforço inválido precisa ser recusado: {text}");

    config["tierEfforts"] = json!({ "basic": "low", "advanced": "maximum" });
    let (failed, text) = save(&world, &argo, &config);
    assert!(!failed, "{text}");
    let saved: Value = serde_json::from_str(&text).expect("configuração gravada");
    assert_eq!(saved["tierEfforts"], json!({ "basic": "low", "advanced": "max" }));

    assert_eq!(effort_args(&world, ModelTier::Basic, None), ["--effort", "low"]);
    assert_eq!(effort_args(&world, ModelTier::Advanced, None), ["--effort", "max"]);
    assert!(effort_args(&world, ModelTier::Intermediate, None).is_empty());
    assert_eq!(effort_args(&world, ModelTier::Advanced, Some("medium")), ["--effort", "medium"]);
}
