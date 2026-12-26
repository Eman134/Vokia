use crate::db::{
    artifact_id, Db,
};

use super::args::MemoryGraphSaveArgs;
use super::file_touches::normalize_graph_path_for_project;
use super::graph_model::{CONFIDENCE_INFERRED, REL_HAS_KEYWORD, REL_TASK_PATH};
use super::graph_query::extract_domain_keywords;
use super::graph_save::{PLAN_REFERENCE_TITLE_MAX_CHARS, insert_memory_graph_fact, read_original_hint};
use super::memories::now_millis_i64;

pub(crate) fn prepopulate_triage_graph_from_work_steps(
    db: &Db,
    project_id: i64,
    card_id: &str,
    _agent: &str,
    block: &str,
) {
    let now_ms = now_millis_i64();
    let project_root = db.project(project_id).ok().map(|p| p.path);
    let card_node = format!("card:{card_id}");
    for line in block.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("files") || trimmed.starts_with("arquivos") {
            if let Some((_, rest)) = trimmed.split_once(':') {
                for token in rest.split(',') {
                    if let Some(path) =
                        normalize_graph_path_for_project(token, project_root.as_deref())
                    {
                        if path.contains('/') || path.contains('.') {
                            let _ = db.upsert_memory_edge(
                                project_id,
                                &card_node,
                                &format!("file:{path}"),
                                REL_TASK_PATH,
                                CONFIDENCE_INFERRED,
                                now_ms,
                            );
                        }
                    }
                }
            }
        }
    }
    if let Ok(backlog) = db.list_backlog(project_id) {
        if let Some(card) = backlog.items.iter().find(|i| i.id == card_id) {
            let text = format!("{} {}", card.title, card.priority.as_deref().unwrap_or(""));
            for kw in extract_domain_keywords(&text, 4) {
                let _ = db.upsert_memory_edge(
                    project_id,
                    &card_node,
                    &format!("keyword:{kw}"),
                    REL_HAS_KEYWORD,
                    CONFIDENCE_INFERRED,
                    now_ms,
                );
            }
        }
    }
}

pub(crate) fn prepopulate_card_graph_from_plan(
    db: &Db,
    project_id: i64,
    card_id: &str,
    agent: &str,
    plan: &crate::db::ItemPlanInput,
) {
    let backlog = match db.list_backlog(project_id) {
        Ok(b) => b,
        Err(_) => return,
    };
    let Some(card) = backlog.items.iter().find(|i| i.id == card_id) else {
        return;
    };
    let is_high_prio = card
        .priority
        .as_deref()
        .map(|p| matches!(p.trim().to_ascii_lowercase().as_str(), "alta" | "high" | "p0" | "p1" | "urgente"))
        .unwrap_or(false);
    let mut files: Vec<String> = Vec::new();
    for m in &card.micro {
        for f in &m.script.files {
            if !f.trim().is_empty() && !files.contains(f) {
                files.push(f.clone());
            }
        }
    }
    let plan_id = artifact_id(card_id);
    let hint = read_original_hint(&plan_id);
    let title: String = card.title.trim().chars().take(PLAN_REFERENCE_TITLE_MAX_CHARS).collect();
    let prio_tag = card
        .priority
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|p| format!(" (prioridade: {p})"))
        .unwrap_or_default();
    let fact = format!("Triagem {card_id}{prio_tag}: plano de \"{title}\" em {plan_id}; leia o original com {hint}.");
    // A referência é única por card: replanejar substitui a anterior, sem passar pela deduplicação por
    // similaridade, que fundiria referências de cards com títulos curtos parecidos.
    let plan_marker = format!("em {plan_id};");
    let previous = db
        .list_project_memories(project_id)
        .unwrap_or_default()
        .into_iter()
        .find(|m| m.is_active() && (m.fact.contains(&hint) || m.fact.contains(&plan_marker)));
    if previous.as_ref().is_some_and(|m| m.fact == fact) {
        return;
    }
    let args = MemoryGraphSaveArgs {
        project_id,
        fact: fact.clone(),
        category: Some(if is_high_prio { "decisao" } else { "triagem" }.to_string()),
        files,
        card_id: Some(card_id.to_string()),
        author: Some(plan.agent.clone().unwrap_or_else(|| agent.to_string())),
        wing: Some("orquestracao".to_string()),
        room: Some("triagem".to_string()),
        supersede_id: previous.map(|m| m.id),
        keywords: extract_domain_keywords(&title, 5),
        relations: Vec::new(),
    };
    let _ = insert_memory_graph_fact(db, &args, &fact, now_millis_i64());
}
