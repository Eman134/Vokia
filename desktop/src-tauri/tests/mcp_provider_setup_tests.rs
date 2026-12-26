use std::path::PathBuf;

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use crate::commands::dispatcher::dispatch;

// Falhas que os testes cobrem: configuração antiga lida como se fosse a nova, JSON que troca o programa pedido,
// JSON que apaga o protocolo de um provedor já cadastrado, comando ausente abrindo terminal à toa e leitura que salva sozinha.

const COMMAND: &str = "cargo";

fn prepare(world: &World, command: &str) -> Result<Value, String> {
    tauri::async_runtime::block_on(dispatch(world.app.handle(), None, "prepare_provider_setup", json!({ "command": command })))
        .expect("comando registrado")
}

fn result_file(prepared: &Value) -> PathBuf {
    PathBuf::from(prepared["directory"].as_str().expect("directory")).join("vokia-provider.json")
}

fn generated(id: &str, command: &str) -> Value {
    json!({
        "id": id,
        "label": "CLI de teste",
        "protocol": "generic-cli",
        "defaultCommand": command,
        "defaultModel": "medio",
        "models": ["leve", "medio"],
        "tiers": { "basic": "leve", "intermediate": "medio", "advanced": "medio" },
    })
}

fn read(world: &World, caller: &Caller, command: &str) -> (bool, String) {
    let outcome = world.command(caller, "read_provider_setup", json!({ "command": command }));
    (outcome.is_error, outcome.text)
}

fn ready_config(world: &World, caller: &Caller, command: &str) -> Option<Value> {
    let (is_error, text) = read(world, caller, command);
    assert!(!is_error, "{text}");
    let mut result: Value = serde_json::from_str(&text).expect("resultado JSON");
    let config = result["config"].take();
    assert_eq!(result["ready"], !config.is_null(), "{text}");
    (!config.is_null()).then_some(config)
}

#[test]
fn cli_grava_a_configuracao_e_o_vokia_le_sem_salvar() {
    let world = world();
    let project = world.project("setup-terminal");
    let argo = world.agent("argo", "Argo", project);

    let prepared = prepare(&world, COMMAND).expect("preparo");
    let file = result_file(&prepared);
    let instructions_name = prepared["instructionsFile"].as_str().unwrap();
    let instructions = std::fs::read_to_string(file.with_file_name(instructions_name)).expect("instruções");
    assert!(instructions.contains(&file.display().to_string()) && instructions.contains("generic-cli"), "{instructions}");
    let prompt = prepared["prompt"].as_str().unwrap();
    assert!(prompt.contains(instructions_name) && !prompt.contains('\n'), "{prompt}");
    assert_eq!(ready_config(&world, &argo, COMMAND), None);

    std::fs::write(&file, format!("```json\n{}\n```", generated("cargo-llm", COMMAND))).unwrap();
    assert_eq!(ready_config(&world, &argo, COMMAND).expect("configuração gravada")["id"], "cargo-llm");
    let registry = world.app.state::<crate::providers::ProviderRegistry>();
    assert!(registry.list().unwrap().iter().all(|provider| provider.id != "cargo-llm"));

    prepare(&world, COMMAND).expect("novo preparo");
    assert_eq!(ready_config(&world, &argo, COMMAND), None);
}

#[test]
fn configuracao_gerada_nao_troca_o_programa_nem_o_protocolo_existente() {
    let world = world();
    let project = world.project("setup-terminal-guarda");
    let argo = world.agent("argo", "Argo", project);
    let file = result_file(&prepare(&world, COMMAND).expect("preparo"));

    std::fs::write(&file, generated("cargo-llm", "outro-programa").to_string()).unwrap();
    let (is_error, text) = read(&world, &argo, COMMAND);
    assert!(is_error && text.contains("outro-programa"), "{text}");

    std::fs::write(&file, generated("claude", COMMAND).to_string()).unwrap();
    let (is_error, text) = read(&world, &argo, COMMAND);
    assert!(is_error && text.contains("claude"), "{text}");

    let registry = world.app.state::<crate::providers::ProviderRegistry>();
    let claude = registry.get("claude").unwrap();
    std::fs::write(&file, generated("meu-claude", &claude.default_command).to_string()).unwrap();
    let config = ready_config(&world, &argo, &claude.default_command).expect("configuração gravada");
    let merged: crate::providers::ProviderConfig = serde_json::from_value(config).unwrap();
    assert_eq!((merged.id.as_str(), merged.protocol), ("claude", claude.protocol));
    assert_eq!(merged.default_model, "medio");
}

#[test]
fn comando_ausente_e_recusado_e_agente_precisa_de_confirmacao_para_preparar() {
    let world = world();
    let project = world.project("setup-terminal-ausente");
    let argo = world.agent("argo", "Argo", project);
    let missing = "cli_inexistente_vokia_setup";
    let error = prepare(&world, missing).expect_err("comando ausente");
    assert!(error.contains(missing), "{error}");

    let outcome = world.command(&argo, "prepare_provider_setup", json!({ "command": COMMAND }));
    assert!(outcome.text.contains("awaiting_user_confirmation"), "{}", outcome.text);
}

#[test]
fn terminal_roda_o_comando_no_lugar_do_shell_e_recusa_comando_com_provedor() {
    let world = world();
    let spawn = |arguments: Value| {
        tauri::async_runtime::block_on(dispatch(world.app.handle(), None, "pty_spawn", arguments)).expect("comando registrado")
    };
    let info = spawn(json!({ "providerId": "shell", "command": "cargo --version" })).expect("terminal");
    let id = info["id"].as_str().unwrap().to_string();
    tauri::async_runtime::block_on(dispatch(world.app.handle(), None, "pty_kill", json!({ "id": id })))
        .expect("comando registrado")
        .expect("encerrar");
    assert_eq!(info["command"], "cargo --version");
    let error = spawn(json!({ "providerId": "claude", "command": "cargo" })).expect_err("command exige shell");
    assert!(error.contains("command"), "{error}");
}
