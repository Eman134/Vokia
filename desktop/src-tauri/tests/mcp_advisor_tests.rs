use serde_json::json;

use super::backlog_tests::world;
use crate::orchestrator::advisor_config::{AdvisorConfig, AdvisorMode, AdvisorSettings};

const ONE_CONSULT: u32 = 1;

fn enable_advisor(world: &super::backlog_tests::World, project: i64, max_consults: u32) {
    let settings = AdvisorSettings { mode: AdvisorMode::Ask, max_consults_per_step: max_consults, ..AdvisorSettings::default() };
    AdvisorConfig::load(world.db())
        .with_settings(Some(project), Some(settings))
        .and_then(|config| config.save(world.db()))
        .unwrap();
}

#[test]
fn consulta_recusada_com_o_advisor_desligado_no_projeto() {
    let world = world();
    let project = world.project("a");
    let forge = world.agent("forge", "Forge", project);

    let outcome = world.call(&forge, "app_command_call", json!({ "name": "ask_advisor", "arguments": {} }));

    assert!(outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("desligado"), "{}", outcome.text);
}

#[test]
fn limite_de_consultas_por_card_barra_a_consulta_antes_de_chamar_o_modelo() {
    let world = world();
    let project = world.project("a");
    let forge = world.agent("forge", "Forge", project);
    let card = world.create(&forge, "Card consultado");
    enable_advisor(&world, project, ONE_CONSULT);
    world.db().add_card_activity(project, &card, "Advisor consultado por forge.").unwrap();

    let outcome = world.call(&forge, "app_command_call", json!({ "name": "ask_advisor", "arguments": { "itemId": card } }));

    assert!(outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("Limite"), "{}", outcome.text);
}

#[test]
fn set_and_get_advisor_config_roundtrip_delegation_review_and_max_rounds() {
    let world = world();
    let project = world.project("a");
    let forge = world.agent("forge", "Forge", project);

    let set = world.call(
        &forge,
        "app_command_call",
        json!({
            "name": "set_advisor_config",
            "arguments": {
                "projectId": project,
                "settings": {
                    "mode": "auto",
                    "delegationReview": true,
                    "maxReviewRounds": 3
                }
            }
        }),
    );
    assert!(!set.is_error, "{}", set.text);

    let get = world.call(&forge, "app_command_call", json!({ "name": "get_advisor_config", "arguments": {} }));
    assert!(!get.is_error, "{}", get.text);
    let parsed: serde_json::Value = serde_json::from_str(&get.text).unwrap();
    let proj = &parsed["projects"][project.to_string()];
    assert_eq!(proj["mode"], "auto");
    assert_eq!(proj["delegationReview"], true);
    assert_eq!(proj["maxReviewRounds"], 3);
}
