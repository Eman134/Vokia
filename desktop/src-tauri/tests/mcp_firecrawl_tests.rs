use std::time::Duration;

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, Outcome, World};
use super::support::{run, send, Request};
use super::*;
use crate::events::DecisionKind;
use crate::firecrawl::{self, FirecrawlConsent};
use crate::orchestrator::firecrawl_consent::{CONSENT_ALLOW, CONSENT_DENY};
use crate::permissions::PermissionLevel;
use crate::state::AppState;

const SCRAPE_URL: &str = "https://example.com";
const SCRAPED_MARKER: &str = "Example Domain";
// O pedido segue para a CLI do agente, que não existe no teste; só importa o consentimento gravado.
const ANSWER_GRACE: Duration = Duration::from_secs(10);

fn scrape_args() -> Value {
    json!({ "tool": "firecrawl_scrape", "arguments": { "url": SCRAPE_URL, "formats": ["markdown"] } })
}

fn consent(world: &World) -> FirecrawlConsent {
    firecrawl::load_settings(world.db()).consent
}

fn open_consents(world: &World) -> Vec<(u64, Vec<String>)> {
    world
        .app
        .state::<AppState>()
        .decisions
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, decision)| decision.kind == DecisionKind::Consentimento)
        .map(|(id, decision)| (*id, decision.options.clone()))
        .collect()
}

// Mesmo transporte do `vokia-cli cmd`, usado por OpenCode, Antigravity e CLIs genéricas.
fn cli_call(world: &World, who: &Caller, name: &str, arguments: Value) -> Outcome {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/call", "params": { "name": name, "arguments": arguments } });
    let reply = run(send(world.port, &Request::post(world.port, &who.token, body)));
    let json = reply.json();
    Outcome {
        is_error: json["result"]["isError"].as_bool().unwrap_or(false),
        text: json["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    }
}

fn answer_as_user(world: &World, id: u64, answer: &str) {
    let app = world.app.handle().clone();
    let answer = answer.to_string();
    run(async move {
        let state = app.state::<AppState>();
        let _ = tokio::time::timeout(
            ANSWER_GRACE,
            crate::orchestrator::answer_decision(&app, &state, id, &answer),
        )
        .await;
    });
}

#[test]
fn primeiro_uso_abre_uma_unica_decisao_de_consentimento_para_todos_os_agentes() {
    let world = world();
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    let worker = world.agent_with_scope("forge", "Forge", project, ToolScope::Worker);

    let first = world.call(&axiom, "firecrawl", scrape_args());
    let second = world.call(&worker, "firecrawl", scrape_args());
    let from_cli = cli_call(&world, &worker, "firecrawl", scrape_args());

    for outcome in [&first, &second, &from_cli] {
        assert!(outcome.is_error, "sem consentimento não pode chamar a rede: {}", outcome.text);
        assert!(outcome.text.contains("consentimento"), "{}", outcome.text);
    }
    let consents = open_consents(&world);
    assert_eq!(consents.len(), 1, "uma decisão só, mesmo com três pedidos");
    assert_eq!(consents[0].1, vec![CONSENT_ALLOW.to_string(), CONSENT_DENY.to_string()]);
    assert_eq!(consent(&world), FirecrawlConsent::Pending);
}

#[test]
fn agente_nao_consegue_conceder_o_proprio_consentimento() {
    let world = world();
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    world.call(&axiom, "firecrawl", scrape_args());
    let (id, _) = open_consents(&world)[0].clone();

    let by_decision = world.call(
        &axiom,
        "app_command_call",
        json!({ "name": "answer_decision", "arguments": { "id": id, "answer": CONSENT_ALLOW } }),
    );
    let by_setting = world.call(
        &axiom,
        "app_command_call",
        json!({ "name": "set_setting", "arguments": { "key": "firecrawl", "value": "{\"consent\":\"granted\"}" } }),
    );
    let by_ui_command = cli_call(
        &world,
        &axiom,
        "save_firecrawl_settings",
        json!({ "consent": "granted" }),
    );

    for outcome in [&by_decision, &by_setting, &by_ui_command] {
        assert!(outcome.is_error, "o agente não pode se autorizar: {}", outcome.text);
    }
    assert_eq!(consent(&world), FirecrawlConsent::Pending);
    assert_eq!(open_consents(&world).len(), 1, "a decisão continua esperando o usuário");
}

#[test]
fn recusa_do_usuario_bloqueia_e_nada_e_entregue_as_clis() {
    let world = world();
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    world.call(&axiom, "firecrawl", scrape_args());
    let (id, _) = open_consents(&world)[0];

    answer_as_user(&world, id, CONSENT_DENY);

    assert_eq!(consent(&world), FirecrawlConsent::Declined);
    let again = world.call(&axiom, "firecrawl", scrape_args());
    assert!(again.is_error);
    assert!(again.text.contains("recusou"), "{}", again.text);
    assert!(open_consents(&world).is_empty(), "recusa não reabre a pergunta");
    assert!(firecrawl::session_server(world.app.handle(), project).is_none());
}

#[test]
fn aceite_do_usuario_entrega_o_firecrawl_na_config_do_claude_com_ferramentas_liberadas() {
    let world = world();
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    assert!(firecrawl::session_server(world.app.handle(), project).is_none());
    world.call(&axiom, "firecrawl", scrape_args());
    let (id, _) = open_consents(&world)[0];

    answer_as_user(&world, id, CONSENT_ALLOW);

    assert_eq!(consent(&world), FirecrawlConsent::Granted);
    let server = firecrawl::session_server(world.app.handle(), project)
        .expect("com consentimento o Firecrawl vai para a sessão");
    let dir = std::env::temp_dir().join(format!("vokia-firecrawl-cfg-{}", std::process::id()));
    let mut session = world
        .server
        .open_session(&dir, super::support::binding("axiom", "Axiom"))
        .expect("sessão");
    session.attach_external(vec![server]).expect("anexar Firecrawl");

    let config = session.config().expect("config da CLI");
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(config.path()).unwrap()).unwrap();
    assert!(written["mcpServers"]["vokia"].is_object(), "o Vokia continua no arquivo");
    assert_eq!(written["mcpServers"]["firecrawl"]["type"], "http");
    assert!(config.allowed_tools().iter().any(|tool| tool == "mcp__firecrawl"));
    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn projeto_somente_leitura_nao_sai_para_a_rede_nem_recebe_o_firecrawl() {
    let world = world();
    let project = world.project("a");
    world
        .db()
        .set_permission_level(project, PermissionLevel::Leitura)
        .unwrap();
    firecrawl::save_settings(
        world.db(),
        &firecrawl::FirecrawlSettings {
            consent: FirecrawlConsent::Granted,
            api_key: None,
        },
    )
    .unwrap();
    let axiom = world.agent("axiom", "Axiom", project);

    let outcome = world.call(&axiom, "firecrawl", scrape_args());

    assert!(outcome.is_error);
    assert!(outcome.text.contains("Somente leitura"), "{}", outcome.text);
    assert!(open_consents(&world).is_empty());
    assert!(firecrawl::session_server(world.app.handle(), project).is_none());
}

// Rede real, fora da suíte padrão: `cargo test firecrawl_live_session`. Com FIRECRAWL_API_KEY usa a chave;
// sem ela vai pelo Keyless, que a Firecrawl pode recusar por IP ("Anonymous keyless access is unavailable").
#[test]
fn firecrawl_live_session_raspa_pagina_real_depois_do_consentimento() {
    let world = world();
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    let api_key = std::env::var("FIRECRAWL_API_KEY").ok();
    let expected_backend = if api_key.is_some() { "api_key" } else { "keyless" };
    world.call(&axiom, "firecrawl", scrape_args());
    let (id, _) = open_consents(&world)[0];
    answer_as_user(&world, id, CONSENT_ALLOW);
    if let Some(key) = api_key {
        let mut settings = firecrawl::load_settings(world.db());
        settings.api_key = Some(key);
        firecrawl::save_settings(world.db(), &settings).unwrap();
    }

    let scraped = world.call(&axiom, "firecrawl", scrape_args());
    let from_cli = cli_call(&world, &axiom, "firecrawl", scrape_args());

    for outcome in [&scraped, &from_cli] {
        assert!(!outcome.is_error, "{}", outcome.text);
        assert!(outcome.text.contains(SCRAPED_MARKER), "{}", outcome.text);
        assert!(outcome.text.contains(expected_backend), "{}", outcome.text);
    }
}

struct ProjectFolder {
    id: i64,
    dir: std::path::PathBuf,
}

impl Drop for ProjectFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

// Projeto apontando para uma pasta real, com o Firecrawl já consentido pelo usuário.
fn granted_project_with_folder(world: &World, tag: &str) -> ProjectFolder {
    let dir = std::env::temp_dir().join(format!("vokia-firecrawl-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let id = world
        .db()
        .insert_project(&crate::db::NewProject {
            name: tag,
            symbol: "folder",
            description: "",
            path: &dir.to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .unwrap()
        .id;
    firecrawl::save_settings(
        world.db(),
        &firecrawl::FirecrawlSettings {
            consent: FirecrawlConsent::Granted,
            api_key: std::env::var("FIRECRAWL_API_KEY").ok(),
        },
    )
    .unwrap();
    ProjectFolder { id, dir }
}

fn parse_args(file_path: &str) -> Value {
    json!({ "tool": "firecrawl_parse", "arguments": { "filePath": file_path } })
}

#[test]
fn parse_recusa_arquivo_fora_do_projeto_antes_de_enviar_qualquer_coisa() {
    let world = world();
    let project = granted_project_with_folder(&world, "parse-fora");
    let axiom = world.agent("axiom", "Axiom", project.id);
    let outside_dir = std::env::temp_dir().join(format!("vokia-firecrawl-segredo-{}", std::process::id()));
    std::fs::create_dir_all(&outside_dir).unwrap();
    let secret = outside_dir.join("segredo.csv");
    std::fs::write(&secret, "chave,valor\n").unwrap();
    let traversal = format!("../{}/segredo.csv", outside_dir.file_name().unwrap().to_string_lossy());

    let absolute = world.call(&axiom, "firecrawl", parse_args(&secret.to_string_lossy()));
    let relative = world.call(&axiom, "firecrawl", parse_args(&traversal));

    for outcome in [&absolute, &relative] {
        assert!(outcome.is_error, "arquivo fora do projeto não pode sair: {}", outcome.text);
        assert!(outcome.text.contains("pasta do projeto"), "{}", outcome.text);
    }
    let _ = std::fs::remove_dir_all(outside_dir);
}

#[test]
fn parse_recusa_formato_nao_suportado_e_arquivo_inexistente() {
    let world = world();
    let project = granted_project_with_folder(&world, "parse-formato");
    let axiom = world.agent("axiom", "Axiom", project.id);
    std::fs::write(project.dir.join("script.sh"), "echo oi\n").unwrap();

    let unsupported = world.call(&axiom, "firecrawl", parse_args("script.sh"));
    let missing = world.call(&axiom, "firecrawl", parse_args("nao-existe.pdf"));

    assert!(unsupported.is_error);
    assert!(unsupported.text.contains("Formato não suportado"), "{}", unsupported.text);
    assert!(missing.is_error);
    assert!(missing.text.contains("Arquivo não encontrado"), "{}", missing.text);
}

// Rede real: `cargo test firecrawl_live_session`. Sem FIRECRAWL_API_KEY a Firecrawl pode recusar por IP.
#[test]
fn firecrawl_live_session_converte_arquivo_do_projeto_em_markdown() {
    let world = world();
    let project = granted_project_with_folder(&world, "parse-live");
    let axiom = world.agent("axiom", "Axiom", project.id);
    std::fs::write(project.dir.join("precos.csv"), "produto,preco\nCafe Vokia,12\n").unwrap();

    let parsed = world.call(&axiom, "firecrawl", parse_args("precos.csv"));
    let from_cli = cli_call(&world, &axiom, "firecrawl", parse_args("precos.csv"));

    for outcome in [&parsed, &from_cli] {
        assert!(!outcome.is_error, "{}", outcome.text);
        assert!(outcome.text.contains("Cafe Vokia"), "{}", outcome.text);
    }
}
