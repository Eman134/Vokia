use std::collections::BTreeMap;

use serde_json::json;

use super::backlog_tests::{world, World};

// Falhas cobertas: agente importado com nome já usado sobrescrevendo o líder, e clonagem de projeto duplicando o elenco.

fn agents(world: &World, project: i64) -> BTreeMap<String, String> {
    let listed = world.db().list_project_agents(project).unwrap();
    listed.into_iter().map(|agent| (agent.id.as_str().to_string(), agent.name)).collect()
}

fn agent_bundle(slug: &str, name: &str) -> String {
    json!({ "schema": "vokia/agent@1", "version": 1, "appVersion": "0.0.0", "payload": { "slug": slug, "name": name, "role": "QA" } }).to_string()
}

#[test]
fn importar_agente_com_nome_repetido_cria_outro_sem_tocar_no_lider() {
    let world = world();
    let project = world.project("port_conflito");
    let db = world.db();
    db.apply_import_bundle(project, &agent_bundle("nina", "Nina"), "clone").unwrap();
    let before = agents(&world, project);

    db.apply_import_bundle(project, &agent_bundle("nina", "Nina Dois"), "clone").unwrap();
    db.apply_import_bundle(project, &agent_bundle("", "Revisor de Texto"), "clone").unwrap();

    let after = agents(&world, project);
    for (id, name) in &before {
        assert_eq!(after.get(id), Some(name), "o agente existente {id} não muda");
    }
    assert_eq!(after.len(), before.len() + 2, "{after:?}");
}

fn flow_bundle() -> String {
    json!({ "schema": "vokia/flow@1", "version": 1, "appVersion": "0.0.0", "payload": {
        "slug": "entrega", "name": "Entrega",
        "layers": [{ "slug": "executar", "name": "Executar", "kind": "implementar", "position": 0 }],
        "agents": [{ "slug": "nina", "name": "Nina", "role": "QA" }],
        "placements": [{ "agentSlug": "nina", "layerSlug": "executar" }]
    } }).to_string()
}

#[test]
fn clonar_tudo_de_outro_projeto_nao_duplica_o_elenco() {
    let world = world();
    let source = world.project("port_origem");
    let target = world.project("port_destino");
    let db = world.db();
    db.apply_import_bundle(source, &flow_bundle(), "clone").unwrap();

    db.clone_from_project(source, target, "all", &[]).unwrap();

    assert_eq!(agents(&world, target), agents(&world, source));
    let roles = |project| db.list_project_roles(project).unwrap().len();
    assert_eq!(roles(target), roles(source));
    let teams = |project| db.orchestration_for_project(project).unwrap().teams.len();
    assert_eq!(teams(target), teams(source));
}
