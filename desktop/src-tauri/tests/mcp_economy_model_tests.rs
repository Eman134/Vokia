use std::path::PathBuf;

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use super::support::{run, FakeCli};
use crate::agents::{Agent, AgentProfile, AgentRegistry};
use crate::commands::ephemeral::send_ephemeral_turn;
use crate::db::{EphemeralMember, ImportStrategy, NewEphemeralRoom};
use crate::orchestrator::economy::{EconomyLevel, ModelPolicy};
use crate::orchestrator::economy_config::{AgentEconomy, EconomyConfig};
use crate::orchestrator::fallback::{resolve_candidates_with, LlmTarget, ResolvedCandidate};
use crate::orchestrator::routing::{RouteReason, StepClass, StepRoute};
use crate::permissions::{ExecutionMode, ExecutionOrigin};
use crate::providers::{ModelTier, ProviderRegistry};
use crate::state::AppState;

// Falhas que o teste cobre: economyModel ignorado sem erro pelo contrato publicado; provedor inexistente ou sem
// ferramentas aceito; update sem o campo mantendo o antigo; campo perdido no pacote exportado; modelo do agente manual
// rebaixado pelo teto; modelo econômico rebaixado, ignorado no Econômico ou usado no Normal; rota automática trocando o
// alvo fixado; escolha do usuário na etapa ignorada; exceção cadastrada perdida; provedor desabilitado deixando o
// agente sem modelo; seguidor do principal mudando de regra; turno sem a marca economyMode.

const MAIN_MODEL: &str = "opus";
const ECONOMY_MODEL: &str = "haiku";

struct Setup {
    world: World,
    who: Caller,
    project: i64,
}

impl Setup {
    fn new() -> Self {
        let world = world();
        let project = world.project_in_dir("economia");
        let who = world.agent("argo", "Argo", project);
        let handle = world.app.handle();
        handle
            .state::<AppState>()
            .permissions
            .set_mode(handle, ExecutionOrigin::project(project), ExecutionMode::Bypass)
            .expect("modo");
        let setup = Self { world, who, project };
        let mut claude = setup.providers().get("claude").expect("preset");
        claude.tiers.basic = ECONOMY_MODEL.to_string();
        claude.tiers.intermediate = "sonnet".to_string();
        claude.tiers.advanced = MAIN_MODEL.to_string();
        setup.providers().save_provider(claude).expect("níveis do claude");
        setup
    }

    fn providers(&self) -> tauri::State<'_, ProviderRegistry> {
        self.world.app.state::<ProviderRegistry>()
    }

    fn command(&self, name: &str, arguments: Value) -> Value {
        let outcome = self.world.command(&self.who, name, arguments);
        assert!(!outcome.is_error, "{name}: {}", outcome.text);
        serde_json::from_str(&outcome.text).unwrap_or(Value::Null)
    }

    fn refused(&self, name: &str, arguments: Value) -> String {
        let outcome = self.world.command(&self.who, name, arguments);
        assert!(outcome.is_error, "{name} deveria recusar: {}", outcome.text);
        outcome.text
    }

    fn draft(&self, extra: Value) -> Value {
        let team = self.world.app.state::<AgentRegistry>().team().expect("time");
        let role = team.profile(&Agent::argo()).expect("argo").role.clone();
        let mut draft = json!({
            "name": "Lyra", "role": role, "avatar": "onix-negro", "cli": "claude", "model": MAIN_MODEL,
            "followDefaultLlm": false, "reasoningEffort": "high", "command": "",
        });
        draft.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        draft
    }

    fn profile(&self, id: &str) -> AgentProfile {
        let team = self.world.app.state::<AgentRegistry>().team().expect("time");
        team.profile(&Agent::from_stored(id).expect("id")).expect("perfil").clone()
    }

    fn set_level(&self, level: EconomyLevel) {
        self.command("set_economy_level", json!({ "level": level.as_setting() }));
    }

    fn run_claude_on(&self, cli: &FakeCli) {
        let mut claude = self.providers().get("claude").expect("preset");
        claude.default_command = format!("'{}'", PathBuf::from(&cli.program).display());
        self.providers().save_provider(claude).expect("CLI falsa");
        let app = &self.world.app;
        app.manage(crate::mcp::McpState::start(app.handle().clone()));
    }

    // Um turno numa thread nova com o agente; devolve o uso gravado na resposta.
    fn thread_turn(&self, agent: &Value, title: &str) -> Value {
        let room = self
            .world
            .db()
            .create_ephemeral_room(&NewEphemeralRoom {
                kind: "chat".to_string(),
                title: title.to_string(),
                project_id: Some(self.project),
                members: vec![EphemeralMember {
                    agent_id: agent["id"].as_str().unwrap().to_string(),
                    project_id: Some(self.project),
                    agent_name: Some("Lyra".to_string()),
                    avatar: None,
                }],
                instructions: String::new(),
                auto_cleanup_hours: None,
                is_temporary: true,
                provider_id: None,
                model: None,
                reasoning_effort: None,
            })
            .expect("sala");
        let handle = self.world.app.handle().clone();
        let result = run(send_ephemeral_turn(handle, room.id, "oi".to_string(), None, None)).expect("turno");
        assert_eq!(result.error, None);
        let usage = result.assistant_message.expect("resposta").usage.expect("uso");
        serde_json::from_str::<Value>(&usage).expect("uso em JSON")
    }

    fn shutdown(&self) {
        self.world.app.state::<AppState>().sessions.adapters().shutdown_all();
    }

    fn pick(&self, profile: &AgentProfile, route: Option<StepRoute>) -> ResolvedCandidate {
        let policy = ModelPolicy { agent: Some(profile.id.clone()), route };
        let providers = self.providers();
        let state = self.world.app.state::<AppState>();
        resolve_candidates_with(&profile.id, profile, &providers, &state, None, &[], None, &policy)
            .into_iter()
            .next()
            .expect("candidato")
    }
}

fn model_and_effort(candidate: &ResolvedCandidate) -> (&str, Option<&str>) {
    (candidate.model.as_str(), candidate.reasoning_effort.as_deref())
}

fn route(user_chosen: bool) -> StepRoute {
    StepRoute {
        class: StepClass::Complex,
        tier: Some(ModelTier::Intermediate),
        effort: Some("low".to_string()),
        reasons: vec![RouteReason::Large],
        user_chosen,
    }
}

fn economy_model() -> Value {
    json!({ "cli": "claude", "model": ECONOMY_MODEL, "reasoningEffort": "low" })
}

#[test]
fn economy_model_e_publicado_validado_e_substituido_pelo_update() {
    let setup = Setup::new();
    let ghost = setup.draft(json!({ "economyModel": { "cli": "nao-existe" } }));
    assert!(setup.refused("create_agent", json!({ "draft": ghost })).contains("nao-existe"));
    let bad_effort = setup.draft(json!({ "economyModel": { "cli": "claude", "reasoningEffort": "enorme" } }));
    setup.refused("create_agent", json!({ "draft": bad_effort }));

    let created = setup.command("create_agent", json!({ "draft": setup.draft(json!({ "economyModel": economy_model() })) }));
    assert_eq!(created["economyModel"]["model"], ECONOMY_MODEL, "{created}");
    assert_eq!(created["economyModel"]["reasoningEffort"], "low");
    let listed = setup.command("list_agents", json!({ "agent": "Lyra" }));
    let found = listed["agents"].as_array().unwrap().iter().find(|agent| agent["id"] == created["id"]).expect("agente");
    assert_eq!(found["economyModel"], created["economyModel"]);

    let cleared = setup.draft(json!({ "economyModel": null }));
    let updated = setup.command("update_agent", json!({ "id": created["id"], "draft": cleared }));
    assert!(updated.get("economyModel").is_none(), "{updated}");

    let builtin = json!({ "agent": "ember", "cli": "claude", "model": MAIN_MODEL, "followDefaultLlm": false, "economyModel": economy_model() });
    let ember = setup.command("update_builtin_llm", builtin);
    assert_eq!(ember["economyModel"]["model"], ECONOMY_MODEL, "{ember}");
    assert_eq!(setup.profile("ember").economy_model.map(|target| target.cli).as_deref(), Some("claude"));

    let mut plain = setup.providers().get("opencode").expect("preset");
    plain.id = "sem-ferramentas".to_string();
    plain.supports_mcp = false;
    plain.tool_transport = Some(crate::providers::ToolTransport::None);
    plain.builtin_seed = false;
    setup.providers().save_provider(plain).expect("provedor sem ferramentas");
    setup.refused(
        "update_builtin_llm",
        json!({ "agent": "ember", "followDefaultLlm": true, "modelTier": "basic", "economyModel": { "cli": "sem-ferramentas", "model": "m" } }),
    );
}

#[test]
fn economy_model_viaja_no_banco_e_no_pacote_e_segura_o_provedor() {
    let setup = Setup::new();
    let mut profile = AgentProfile::for_thread("bia", "claude", MAIN_MODEL);
    profile.name = "Bia".to_string();
    profile.role = "QA".to_string();
    profile.economy_model = Some(LlmTarget {
        cli: "codex".to_string(),
        model_tier: Some(ModelTier::Basic),
        model: None,
        reasoning_effort: None,
    });
    let db = setup.world.db();
    db.seed_project_agents_if_empty(setup.project, std::slice::from_ref(&profile)).expect("grava");
    let stored = db.read_project_agent(setup.project, "bia").expect("lê").expect("agente");
    assert_eq!(stored.economy_model, profile.economy_model);

    let bundle = db.export_agent_bundle(setup.project, "bia").expect("exporta");
    assert!(bundle.contains("economyModel"), "{bundle}");
    let other = setup.world.project("destino");
    db.apply_import_bundle(other, &bundle, ImportStrategy::Overwrite).expect("importa");
    let imported = db.read_project_agent(other, "bia").expect("lê").expect("agente importado");
    assert_eq!(imported.economy_model, profile.economy_model);

    let own = setup.draft(json!({ "economyModel": { "cli": "codex", "model": "mini" } }));
    setup.command("create_agent", json!({ "draft": own }));
    assert!(setup.refused("delete_provider", json!({ "id": "codex" })).contains("Lyra"));
}

#[test]
fn modo_economico_respeita_o_modelo_fixado_no_agente() {
    let setup = Setup::new();
    let created = setup.command("create_agent", json!({ "draft": setup.draft(json!({})) }));
    let id = created["id"].as_str().unwrap().to_string();
    let plain = setup.profile(&id);
    let mut chosen = plain.clone();
    chosen.economy_model = serde_json::from_value(economy_model()).expect("alvo");

    let normal = setup.pick(&chosen, None);
    assert_eq!(model_and_effort(&normal), (MAIN_MODEL, Some("high")));
    assert!(!normal.economy_mode);
    assert_eq!(model_and_effort(&setup.pick(&chosen, Some(route(false)))), ("sonnet", Some("low")));

    setup.set_level(EconomyLevel::Economic);
    // Caso 3: sem modelo econômico, o mesmo modelo, sem o teto global nem a rota automática.
    let same = setup.pick(&plain, Some(route(false)));
    assert_eq!(model_and_effort(&same), (MAIN_MODEL, Some("high")));
    assert!(same.economy_mode);
    // Caso 2 e 5: o modelo econômico vale, sem teto nem rota automática.
    let economic = setup.pick(&chosen, Some(route(false)));
    assert_eq!(model_and_effort(&economic), (ECONOMY_MODEL, Some("low")));
    let mut pricey = chosen.clone();
    pricey.economy_model.as_mut().unwrap().model = Some(MAIN_MODEL.to_string());
    pricey.economy_model.as_mut().unwrap().reasoning_effort = Some("high".to_string());
    assert_eq!(model_and_effort(&setup.pick(&pricey, None)), (MAIN_MODEL, Some("high")));
    // Caso 5: a escolha explícita do usuário na etapa continua valendo.
    assert_eq!(model_and_effort(&setup.pick(&chosen, Some(route(true)))), ("sonnet", Some("low")));
    assert_eq!(model_and_effort(&setup.pick(&plain, Some(route(true)))), ("sonnet", Some("low")));
    // Caso 7: o modelo escolhido na thread descarta o econômico.
    let in_thread = chosen.clone().running_on("claude", "sonnet");
    assert_eq!(setup.pick(&in_thread, None).model, "sonnet");

    // Caso 4: a exceção do agente vale quando não há modelo econômico; havendo, ele vence.
    let rule = AgentEconomy { exempt: false, tier_cap: Some(ModelTier::Basic), effort_cap: Some("low".to_string()) };
    let mut config = EconomyConfig::default();
    config.agents.insert(id, rule);
    setup.command("set_economy_config", json!({ "config": config }));
    assert_eq!(model_and_effort(&setup.pick(&plain, None)), (ECONOMY_MODEL, Some("low")));
    assert_eq!(setup.pick(&pricey, None).model, MAIN_MODEL);

    // Caso 3: provedor do modelo econômico indisponível volta ao modelo do perfil.
    setup.command("set_economy_config", json!({ "config": EconomyConfig::default() }));
    let mut offline = plain.clone();
    offline.economy_model = serde_json::from_value(json!({ "cli": "codex", "model": "mini" })).expect("alvo");
    assert_eq!(setup.pick(&offline, None).cli, "codex");
    setup.command("set_provider_enabled", json!({ "id": "codex", "enabled": false }));
    let back = setup.pick(&offline, None);
    assert_eq!((back.cli.as_str(), back.model.as_str()), ("claude", MAIN_MODEL));

    // Caso 1: quem segue o principal continua no teto do modo Econômico.
    let mut follower = chosen.clone();
    follower.follow_default_llm = true;
    follower.model_tier = Some(ModelTier::Advanced);
    follower.model = String::new();
    assert_eq!(model_and_effort(&setup.pick(&follower, None)), ("sonnet", Some("medium")));
}

#[test]
fn turno_da_thread_roda_no_modelo_economico_e_marca_o_uso() {
    let setup = Setup::new();
    let line = json!({
        "type": "result", "subtype": "success", "result": "feito", "is_error": false,
        "usage": { "input_tokens": 10, "output_tokens": 2 },
    });
    // Lê só a primeira linha: a CLI mantém a entrada aberta, e ler até o fim travaria o turno.
    let cli = FakeCli::from_source(&format!(
        "fn main() {{ let args: Vec<String> = std::env::args().skip(1).collect(); \
         std::fs::write(std::env::current_exe().unwrap().with_file_name(\"args.txt\"), args.join(\"\\n\")).unwrap(); \
         let _ = std::io::stdin().read_line(&mut String::new()); println!(\"{{}}\", {:?}); }}",
        line.to_string(),
    ));
    setup.run_claude_on(&cli);
    let created = setup.command("create_agent", json!({ "draft": setup.draft(json!({ "economyModel": economy_model() })) }));
    let normal = setup.thread_turn(&created, "normal");
    assert!(normal.get("economyMode").is_none(), "{normal}");
    assert!(cli.received().contains(&format!("--model\n{MAIN_MODEL}")), "{}", cli.received());

    setup.set_level(EconomyLevel::Economic);
    let economic = setup.thread_turn(&created, "econômica");
    assert_eq!(economic["economyMode"], true, "{economic}");
    assert!(cli.received().contains(&format!("--model\n{ECONOMY_MODEL}")), "{}", cli.received());
    setup.shutdown();
}

#[test]
fn modelo_economico_sem_limite_volta_ao_modelo_do_agente_antes_dos_reservas() {
    let setup = Setup::new();
    let answer = |is_error: bool, result: &str| {
        json!({
            "type": "result", "subtype": "success", "result": result, "is_error": is_error,
            "usage": { "input_tokens": 10, "output_tokens": 2 },
        })
        .to_string()
    };
    // Só o modelo econômico está sem limite de uso.
    let cli = FakeCli::from_source(&format!(
        "fn main() {{ let args: Vec<String> = std::env::args().skip(1).collect(); \
         std::fs::write(std::env::current_exe().unwrap().with_file_name(\"args.txt\"), args.join(\"\\n\")).unwrap(); \
         let _ = std::io::stdin().read_line(&mut String::new()); \
         let limited = args.iter().any(|arg| arg == {ECONOMY_MODEL:?}); \
         println!(\"{{}}\", if limited {{ {:?} }} else {{ {:?} }}); }}",
        answer(true, "You've hit your limit"),
        answer(false, "feito"),
    ));
    setup.run_claude_on(&cli);
    let reserve = json!([{ "cli": "claude", "model": "sonnet" }]);
    let draft = setup.draft(json!({ "economyModel": economy_model(), "fallback": reserve }));
    let created = setup.command("create_agent", json!({ "draft": draft }));
    setup.set_level(EconomyLevel::Economic);

    // O segundo turno já parte do desvio registrado: nele o modelo do agente também não pode ser rebaixado.
    for title in ["limite", "seguinte"] {
        let usage = setup.thread_turn(&created, title);
        assert_eq!(usage["isFallback"], true, "{title}: {usage}");
        let received = cli.received();
        assert!(received.contains(&format!("--model\n{MAIN_MODEL}")), "{title}: {received}");
        assert!(received.contains("--effort\nhigh"), "{title}: {received}");
    }
    setup.shutdown();
}
