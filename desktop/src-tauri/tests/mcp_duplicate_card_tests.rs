use serde_json::{json, Value};

use super::backlog_tests::{world, World};
use crate::db::{BacklogItem, ItemPlanInput};

const PROPOSAL: &str = "Entrega o login completo.\n#lote 1|Só a base|Base mínima|Criar tabela";
const BACKLOG_COLUMN: &str = "Backlog";
const READY_COLUMN: &str = "Ready";
const DONE_COLUMN: &str = "Done";

fn card(world: &World, project: i64, id: &str) -> BacklogItem {
    world
        .cards(project)
        .into_iter()
        .find(|card| card.id == id)
        .unwrap_or_else(|| panic!("card {id} ausente"))
}

fn finished_card_with_plan(world: &World, project: i64) -> String {
    let argo = world.agent("argo", "Argo", project);
    let id = world.create(&argo, "Login");
    let db = world.db();
    let mut item = card(world, project, &id);
    item.description = Some("Entrar com e-mail e senha".to_string());
    item.tags = vec!["auth".to_string(), "em andamento".to_string(), "triagem".to_string()];
    item.effort = Some(3);
    item.estimate = Some("M".to_string());
    item.criteria = vec![serde_json::from_value(json!({ "id": "c1", "text": "Entra com senha válida", "done": true })).unwrap()];
    item.branch = Some("feat/login".to_string());
    item.worktree_path = Some("C:/wt/login".to_string());
    item.column = Some(DONE_COLUMN.to_string());
    db.save_backlog_item(project, &item).unwrap();
    db.move_backlog_item(project, &id, DONE_COLUMN).unwrap();
    db.save_item_plan(
        project,
        &id,
        &ItemPlanInput {
            state: "proposto".to_string(),
            proposal: Some(PROPOSAL.to_string()),
            plan: None,
            agent: None,
            public_id: None,
        },
    )
    .unwrap();
    db.move_backlog_item(project, &id, DONE_COLUMN).unwrap();
    id
}

fn duplicate(world: &World, who: &super::backlog_tests::Caller, project: i64, id: &str) -> Value {
    let outcome = world.command(who, "duplicate_backlog_item", json!({ "projectId": project, "itemId": id }));
    assert!(!outcome.is_error, "{}", outcome.text);
    serde_json::from_str(&outcome.text).unwrap_or_else(|error| panic!("{error}: {}", outcome.text))
}

#[test]
fn duplicar_card_concluido_copia_conteudo_e_plano_proposto_sem_execucao() {
    let world = world();
    let project = world.project("dup");
    let argo = world.agent("argo", "Argo", project);
    let id = finished_card_with_plan(&world, project);

    let copy = duplicate(&world, &argo, project, &id);

    let copy_id = copy["id"].as_str().expect("id da cópia");
    assert_ne!(copy_id, id);
    let stored = card(&world, project, copy_id);
    assert_eq!(stored.title, "Login (cópia)");
    assert_eq!(stored.column.as_deref(), Some(BACKLOG_COLUMN));
    assert_eq!(stored.description.as_deref(), Some("Entrar com e-mail e senha"));
    assert_eq!(stored.tags, vec!["auth".to_string()]);
    assert_eq!(stored.effort, Some(3));
    assert_eq!(stored.estimate.as_deref(), Some("M"));
    assert_eq!(stored.criteria.len(), 1);
    assert!(!stored.criteria[0].done, "critério deveria voltar desmarcado");
    assert!(stored.branch.is_none() && stored.worktree_path.is_none() && stored.sprint_id.is_none());
    assert!(stored.links.is_empty());
    assert_ne!(stored.column.as_deref(), Some(READY_COLUMN));

    let plan = world
        .db()
        .list_backlog(project)
        .unwrap()
        .plans
        .into_iter()
        .find(|entry| entry.item_id == copy_id)
        .expect("plano da cópia");
    assert_eq!(plan.state, "proposto");
    assert_eq!(plan.proposal.as_deref(), Some(PROPOSAL));
    assert_eq!(card(&world, project, &id).column.as_deref(), Some(DONE_COLUMN));
}

#[test]
fn duplicar_duas_vezes_nao_repete_titulo_de_card_aberto() {
    let world = world();
    let project = world.project("dup2");
    let argo = world.agent("argo", "Argo", project);
    let id = world.create(&argo, "Relatório");

    let first = duplicate(&world, &argo, project, &id);
    let second = duplicate(&world, &argo, project, &id);

    assert_eq!(first["title"], "Relatório (cópia)");
    assert_eq!(second["title"], "Relatório (cópia 2)");
}

#[test]
fn duplicar_card_inexistente_devolve_erro_legivel_e_nao_cria_card() {
    let world = world();
    let project = world.project("dup3");
    let argo = world.agent("argo", "Argo", project);

    let outcome = world.command(&argo, "duplicate_backlog_item", json!({ "projectId": project, "itemId": "T99" }));

    assert!(outcome.is_error);
    assert!(world.cards(project).is_empty());
}
