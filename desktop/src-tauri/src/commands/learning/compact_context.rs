use crate::db::{
    memory_node_id, Db, ProjectMemory,
};

use super::context_graph::build_context_graph;
use super::graph_model::ContextGraphNode;

pub(super) const MAX_COMPACT_DECISIONS: usize = 6;
pub(super) const MAX_COMPACT_KEYWORDS: usize = 10;
pub(super) const MAX_COMPACT_MEMORIES: usize = 5;
pub(super) const MAX_COMPACT_FILES: usize = 8;

pub(super) const ESSENTIAL_PRIORITY: u8 = 0;
pub(super) const COMPACTED_LINE_CHARS: usize = 96;
pub(super) const COMPACTED_NOTE: &str = "[contexto compactado: %d linhas resumidas; memory_graph_query traz o conteúdo completo]";

pub(super) struct ContextLine {
    pub(super) priority: u8,
    pub(super) text: String,
    pub(super) memory_id: Option<String>,
}

impl ContextLine {
    pub(super) fn new(priority: u8, text: String) -> Self {
        Self { priority, text, memory_id: None }
    }

    pub(super) fn memory(priority: u8, text: String, memory_id: &str) -> Self {
        Self { priority, text, memory_id: Some(memory_id.to_string()) }
    }
}

pub(super) fn context_chars(lines: &[ContextLine]) -> usize {
    lines.iter().map(|line| line.text.chars().count() + 1).sum()
}

// Estouro de orçamento nunca corta o fim: as linhas menos importantes encurtam primeiro, depois saem (com contagem), e o essencial fica.
pub(super) struct FittedContext {
    pub(super) text: String,
    pub(super) memory_ids: Vec<String>,
}

pub(super) fn fit_context_lines(mut lines: Vec<ContextLine>, max_chars: usize) -> FittedContext {
    let mut compacted = 0usize;
    let lowest = lines.iter().map(|line| line.priority).max().unwrap_or(ESSENTIAL_PRIORITY);
    for priority in (ESSENTIAL_PRIORITY + 1..=lowest).rev() {
        for index in 0..lines.len() {
            if context_chars(&lines) <= max_chars {
                break;
            }
            let line = &mut lines[index];
            if line.priority == priority && line.text.chars().count() > COMPACTED_LINE_CHARS {
                let head: String = line.text.chars().take(COMPACTED_LINE_CHARS - 1).collect();
                line.text = format!("{head}…");
                compacted += 1;
            }
        }
    }
    while context_chars(&lines) > max_chars {
        let Some(index) = lines.iter().rposition(|line| line.priority > ESSENTIAL_PRIORITY) else {
            break;
        };
        lines.remove(index);
        compacted += 1;
    }
    let mut memory_ids: Vec<String> = lines.iter().filter_map(|line| line.memory_id.clone()).collect();
    memory_ids.sort();
    memory_ids.dedup();
    let mut texts: Vec<String> = lines.into_iter().map(|line| line.text).collect();
    if compacted > 0 {
        let note = COMPACTED_NOTE.replace("%d", &compacted.to_string());
        texts.insert(texts.len().saturating_sub(1), note);
    }
    let joined = texts.join("\n");
    let text = if joined.chars().count() <= max_chars {
        joined
    } else {
        let clipped: String = joined.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{clipped}…")
    };
    FittedContext { text, memory_ids }
}

pub(crate) fn build_compact_memory_context(
    db: &Db,
    project_id: i64,
    item_id: Option<&str>,
    agent: Option<&str>,
    max_chars: usize,
) -> String {
    let memories: Vec<ProjectMemory> = db
        .list_project_memories(project_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.is_active())
        .collect();
    let graph = build_context_graph(db, project_id).ok();
    if memories.is_empty() && graph.as_ref().is_none_or(|g| g.nodes.is_empty()) {
        return String::new();
    }
    let mut lines: Vec<ContextLine> = vec![ContextLine::new(0, "[memória e grafo do projeto — camadas]".to_string())];
    if let Some(target_card) = item_id {
        if let Ok(backlog) = db.list_backlog(project_id) {
            if let Some(card) = backlog.items.iter().find(|i| i.id == target_card) {
                let prio = card.priority.as_deref().unwrap_or("normal");
                lines.push(ContextLine::new(0, format!("[prioridade da task] {target_card} ({prio}): {}", card.title)));
            }
        }
        let card_mems: Vec<&ProjectMemory> = memories
            .iter()
            .filter(|m| m.source == target_card || m.fact.contains(target_card))
            .take(3)
            .collect();
        for mem in card_mems {
            lines.push(ContextLine::memory(0, format!("- [contexto triagem] {}", mem.fact.trim()), &mem.id));
        }
    }
    let mut prioritized: Vec<&ProjectMemory> = memories
        .iter()
        .filter(|m| {
            m.pinned
                || m.source == "decisao"
                || m.source == "macro"
                || m.source == "arquitetura"
                || m.source == "mapa-arquivos"
                || agent.is_some_and(|a| m.author.as_deref() == Some(a))
        })
        .take(6)
        .collect();
    if prioritized.len() < 4 {
        for mem in memories.iter().take(6) {
            if !prioritized.iter().any(|p| p.id == mem.id) {
                prioritized.push(mem);
            }
            if prioritized.len() >= 6 {
                break;
            }
        }
    }
    if !prioritized.is_empty() {
        lines.push(ContextLine::new(1, "[núcleo] Visão macro e fatos ativos:".to_string()));
        for mem in prioritized {
            let palace = match (mem.wing.as_deref(), mem.room.as_deref()) {
                (Some(w), Some(r)) => format!("{w}/{r}"),
                _ => mem.source.clone(),
            };
            lines.push(ContextLine::memory(1, format!("- [{palace}] {}", mem.fact.trim()), &mem.id));
        }
    }
    if let Some(graph) = &graph {
        let keywords: Vec<&str> = graph
            .nodes
            .iter()
            .filter(|n| n.kind == "keyword")
            .map(|n| n.label.as_str())
            .take(10)
            .collect();
        if !keywords.is_empty() {
            lines.push(ContextLine::new(2, format!("[palavras-chave] {}", keywords.join(", "))));
        }
        let files: Vec<&ContextGraphNode> = graph
            .nodes
            .iter()
            .filter(|n| n.kind == "file")
            .take(10)
            .collect();
        if !files.is_empty() {
            let file_list = files
                .iter()
                .map(|f| f.label.as_str())
                .collect::<Vec<_>>()
                .join(", ");
            lines.push(ContextLine::new(2, format!("[palácio/mapa] Arquivos ativos: {file_list}")));
        }
        if let Some(target_card) = item_id {
            let card_node = format!("card:{target_card}");
            let related_files: Vec<&str> = graph
                .edges
                .iter()
                .filter(|e| e.source == card_node && e.target.starts_with("file:"))
                .map(|e| e.target.trim_start_matches("file:"))
                .take(8)
                .collect();
            if !related_files.is_empty() {
                lines.push(ContextLine::new(1, format!(
                    "[grafo] {target_card} toca: {}",
                    related_files.join(", ")
                )));
            }
        }
        for opt in graph.optimizations.iter().take(2) {
            lines.push(ContextLine::new(3, format!("- [{}] {}", opt.kind, opt.message)));
        }
    }
    lines.push(ContextLine::new(0, "[ferramentas] Antes de implementar ou decidir, chame memory_graph_query(query=\"palavra-chave ou item-XX\") para puxar decisões e arquivos ligados; ao concluir/decidir algo durável, salve com memory_graph_save(fact, category=\"decisao|macro|mapa-arquivos\", keywords=[...], files=[...], card_id).".to_string()));
    let fitted = fit_context_lines(lines, max_chars);
    let node_ids: Vec<String> = fitted.memory_ids.iter().map(|id| memory_node_id(id)).collect();
    let _ = db.record_context_usage(project_id, &node_ids, chrono::Utc::now().timestamp_millis());
    fitted.text
}
