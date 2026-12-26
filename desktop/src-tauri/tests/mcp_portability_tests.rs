use std::collections::BTreeMap;

use serde_json::json;

use super::backlog_tests::{world, World};
use crate::i18n::Locale;
use crate::db::{CloneKind, ImportStrategy, LayerDraft, OrchestrationSeed, OrchestrationSettings, PlacementDraft, TeamDraft};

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
    db.apply_import_bundle(project, &agent_bundle("nina", "Nina"), ImportStrategy::Clone).unwrap();
    let before = agents(&world, project);

    db.apply_import_bundle(project, &agent_bundle("nina", "Nina Dois"), ImportStrategy::Clone).unwrap();
    db.apply_import_bundle(project, &agent_bundle("", "Revisor de Texto"), ImportStrategy::Clone).unwrap();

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
    db.apply_import_bundle(source, &flow_bundle(), ImportStrategy::Clone).unwrap();

    db.clone_from_project(source, target, CloneKind::All, &[]).unwrap();

    assert_eq!(agents(&world, target), agents(&world, source));
    let roles = |project| db.list_project_roles(project).unwrap().len();
    assert_eq!(roles(target), roles(source));
    let teams = |project| db.orchestration_for_project(project).unwrap().teams.len();
    assert_eq!(teams(target), teams(source));
}

fn placed(world: &World, project: i64, flow: &str) -> Vec<String> {
    let snapshot = world.db().orchestration_for_project(project).unwrap();
    let mut agents: Vec<String> = snapshot.placements.into_iter().filter(|p| p.team_id == flow).map(|p| p.agent_id).collect();
    agents.sort();
    agents
}

#[test]
fn outro_fluxo_com_os_mesmos_agentes_nao_esvazia_o_primeiro() {
    let world = world();
    let project = world.project("port_segundo_fluxo");
    let db = world.db();
    db.apply_import_bundle(project, &flow_bundle(), ImportStrategy::Reuse).unwrap();

    db.apply_import_bundle(project, &flow_bundle(), ImportStrategy::Reuse).unwrap();

    assert_eq!(placed(&world, project, "entrega"), ["nina"]);
    assert_eq!(placed(&world, project, "entrega-2"), ["nina2"]);
    assert_eq!(agents(&world, project)["nina2"], "Nina 2", "o nome distingue a cópia");
}

#[test]
fn preset_aplicado_antes_da_primeira_abertura_nao_e_desfeito_pelo_fluxo_padrao() {
    let world = world();
    let project = world.project("port_primeira_abertura");
    let db = world.db();
    db.apply_import_bundle(project, &flow_bundle(), ImportStrategy::Reuse).unwrap();

    let seed = OrchestrationSeed {
        settings: OrchestrationSettings::default(),
        layers: Vec::new(),
        team: TeamDraft { id: None, name: "Time".to_string(), instructions: None },
        leader_agent: None,
        start: None,
        end: None,
        placements: Vec::new(),
        gateways: Vec::new(),
        edges: Vec::new(),
    };

    assert!(!db.seed_orchestration_for_project(project, &seed).unwrap(), "o projeto já tem um fluxo");
}

// O elenco geral ocupa o fluxo padrão sem ter registro próprio no projeto.
#[test]
fn agente_posicionado_sem_registro_no_projeto_tambem_nao_e_movido() {
    let world = world();
    let project = world.project("port_elenco_geral");
    let db = world.db();
    let seed = OrchestrationSeed {
        settings: OrchestrationSettings::default(),
        layers: vec![LayerDraft { id: None, name: "Base".to_string(), description: String::new(), kind: "implementar".to_string(), instructions: String::new() }],
        team: TeamDraft { id: None, name: "Time".to_string(), instructions: None },
        leader_agent: None,
        start: None,
        end: None,
        placements: vec![PlacementDraft {
            agent_id: "nina".to_string(), team_id: "time".to_string(), layer_id: "base".to_string(), instructions: String::new(),
            max_instances: 1, pos_x: None, pos_y: None, criteria: String::new(), max_worktrees: None,
        }],
        gateways: Vec::new(),
        edges: Vec::new(),
    };
    db.seed_orchestration_for_project(project, &seed).unwrap();

    db.apply_import_bundle(project, &flow_bundle(), ImportStrategy::Reuse).unwrap();

    assert_eq!(placed(&world, project, "time"), ["nina"]);
    assert_eq!(placed(&world, project, "entrega"), ["nina2"]);
}

#[test]
fn sobrescrever_um_fluxo_tira_dele_quem_nao_esta_no_pacote() {
    let world = world();
    let project = world.project("port_sobrescrever");
    let db = world.db();
    db.apply_import_bundle(project, &flow_bundle(), ImportStrategy::Reuse).unwrap();
    let other = flow_bundle().replace("nina", "lia").replace("Nina", "Lia");

    db.apply_import_bundle(project, &other, ImportStrategy::Overwrite).unwrap();

    assert_eq!(placed(&world, project, "entrega"), ["lia"]);
}

#[test]
fn clonagem_que_falha_no_meio_nao_deixa_nada_no_destino() {
    let world = world();
    let (source, target) = (world.project("port_falha_origem"), world.project("port_falha_destino"));
    let db = world.db();
    db.apply_import_bundle(source, &flow_bundle(), ImportStrategy::Reuse).unwrap();
    let before = agents(&world, target);

    let ids = ["nina".to_string(), "inexistente".to_string()];
    db.clone_from_project(source, target, CloneKind::Agent, &ids).unwrap_err();

    assert_eq!(agents(&world, target), before);
}

#[test]
fn previa_acusa_o_mesmo_conflito_que_a_importacao_encontra() {
    let world = world();
    let project = world.project("port_previa");
    let db = world.db();
    let role = json!({ "schema": "vokia/role@1", "payload": { "slug": "", "name": "Revisor Final" } }).to_string();
    db.apply_import_bundle(project, &role, ImportStrategy::Reuse).unwrap();
    let agent = json!({ "schema": "vokia/agent@1", "payload": { "slug": "bia", "name": "Bia",
        "embeddedRole": { "slug": "", "name": "Revisor Final" } } }).to_string();

    assert_eq!(db.preview_import_bundle(project, &agent).unwrap().conflicts, ["Role: Revisor Final"]);
}

#[test]
fn erro_do_pacote_sai_no_idioma_pedido_e_estrategia_desconhecida_e_recusada() {
    let world = world();
    let project = world.project("port_erros");
    let error = world.db().preview_import_bundle(project, r#"{"schema":"vokia/outro@9","payload":{}}"#).unwrap_err();

    assert_eq!(error.display(Locale::PtBr), "Formato de pacote não suportado: vokia/outro@9");
    assert_eq!(error.display(Locale::EnUs), "Unsupported bundle format: vokia/outro@9");
    assert!(serde_json::from_value::<ImportStrategy>(json!("mesclar")).is_err());
}
