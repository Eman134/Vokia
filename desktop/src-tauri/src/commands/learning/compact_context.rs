use crate::db::{memory_node_id, Db, MemoryCategory, ProjectMemory};
use crate::i18n::{self, Locale};

use super::context_graph::build_context_graph_with_focus;
use super::graph_model::ContextGraphNode;

pub(super) const MAX_COMPACT_DECISIONS: usize = 6;
pub(super) const MAX_COMPACT_KEYWORDS: usize = 10;
pub(super) const MAX_COMPACT_MEMORIES: usize = 5;
pub(super) const MAX_COMPACT_FILES: usize = 8;

const MAX_CORE_MEMORIES: usize = 6;
const MAX_STATIC_PINNED_SLOTS: usize = 2;
const MAX_QUERY_MATCHED_SLOTS: usize = 4;

pub(super) const ESSENTIAL_PRIORITY: u8 = 0;
pub(super) const COMPACTED_LINE_CHARS: usize = 96;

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

pub(super) fn fit_context_lines(
    mut lines: Vec<ContextLine>,
    max_chars: usize,
    locale: Locale,
) -> FittedContext {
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
        let count = compacted.to_string();
        let note = i18n::format(locale, "memoryGraph.compactContext.compactedNote", &[("count", &count)]);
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

fn category_weight(mem: &ProjectMemory) -> u8 {
    if mem.source == "triagem" {
        return 0;
    }
    match mem.category {
        MemoryCategory::Pitfall | MemoryCategory::Preference => 4,
        MemoryCategory::Decision | MemoryCategory::Architecture | MemoryCategory::Convention => 3,
        MemoryCategory::Domain => 2,
    }
}

fn select_core_memories(
    db: &Db,
    project_id: i64,
    memories: &[ProjectMemory],
    exclude_ids: &[&str],
    agent: Option<&str>,
    query: Option<&str>,
) -> Vec<(u8, ProjectMemory)> {
    let mut selected: Vec<(u8, ProjectMemory)> = Vec::new();
    let already_picked = |picked: &[(u8, ProjectMemory)], id: &str| {
        exclude_ids.contains(&id) || picked.iter().any(|(_, m)| m.id == id)
    };

    // 1. Memórias relevantes ao pedido/objetivo atual via FTS5, priorizando pitfalls/preferências/decisões.
    if let Some(q) = query.map(str::trim).filter(|s| !s.is_empty()) {
        let mut matched = db.search_project_memories(project_id, q, 8).unwrap_or_default();
        matched.sort_by(|a, b| category_weight(b).cmp(&category_weight(a)));
        for mem in matched {
            if selected.len() >= MAX_QUERY_MATCHED_SLOTS {
                break;
            }
            if mem.is_active() && !already_picked(&selected, &mem.id) {
                selected.push((1, mem));
            }
        }
    }

    // 2. Memórias fixadas/macro limitadas para nunca sufocar fatos específicos ou recentes.
    let mut pinned_added = 0usize;
    for mem in memories.iter().filter(|m| m.pinned || m.source == "macro") {
        if selected.len() >= MAX_CORE_MEMORIES || pinned_added >= MAX_STATIC_PINNED_SLOTS {
            break;
        }
        if !already_picked(&selected, &mem.id) {
            selected.push((2, mem.clone()));
            pinned_added += 1;
        }
    }

    // 3. Decisões, pitfalls, arquitetura ou memórias do próprio agente.
    let mut rest: Vec<&ProjectMemory> = memories
        .iter()
        .filter(|m| !already_picked(&selected, &m.id))
        .collect();
    rest.sort_by(|a, b| {
        let a_agent = agent.is_some_and(|ag| a.author.as_deref() == Some(ag));
        let b_agent = agent.is_some_and(|ag| b.author.as_deref() == Some(ag));
        category_weight(b)
            .cmp(&category_weight(a))
            .then_with(|| b_agent.cmp(&a_agent))
            .then_with(|| b.updated_at.cmp(&a.updated_at))
    });
    for mem in rest {
        if selected.len() >= MAX_CORE_MEMORIES {
            break;
        }
        selected.push((1, mem.clone()));
    }
    selected
}

#[cfg(test)]
pub(crate) fn build_compact_memory_context(
    db: &Db,
    project_id: i64,
    item_id: Option<&str>,
    agent: Option<&str>,
    max_chars: usize,
) -> String {
    build_compact_memory_context_for_query(db, project_id, item_id, agent, None, max_chars)
}

pub(crate) fn build_compact_memory_context_for_query(
    db: &Db,
    project_id: i64,
    item_id: Option<&str>,
    agent: Option<&str>,
    query: Option<&str>,
    max_chars: usize,
) -> String {
    let locale = i18n::locale_from_db(db);
    let memories: Vec<ProjectMemory> = db
        .list_project_memories(project_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|m| m.is_active())
        .collect();
    let graph = build_context_graph_with_focus(db, project_id, &[], false).ok();
    if memories.is_empty() && graph.as_ref().is_none_or(|g| g.nodes.is_empty()) {
        return String::new();
    }
    let mut lines: Vec<ContextLine> = vec![ContextLine::new(
        0,
        i18n::text(locale, "memoryGraph.compactContext.header").to_string(),
    )];
    let mut card_mem_ids: Vec<&str> = Vec::new();
    if let Some(target_card) = item_id {
        if let Ok(backlog) = db.list_backlog(project_id) {
            if let Some(card) = backlog.items.iter().find(|i| i.id == target_card) {
                let prio = card.priority.as_deref().unwrap_or("normal");
                lines.push(ContextLine::new(
                    0,
                    i18n::format(
                        locale,
                        "memoryGraph.compactContext.taskPriority",
                        &[("card", target_card), ("priority", prio), ("title", &card.title)],
                    ),
                ));
            }
        }
        for mem in memories
            .iter()
            .filter(|m| m.source == target_card || m.fact.contains(target_card))
            .take(3)
        {
            card_mem_ids.push(mem.id.as_str());
            lines.push(ContextLine::memory(
                0,
                i18n::format(
                    locale,
                    "memoryGraph.compactContext.triageItem",
                    &[("fact", mem.fact.trim())],
                ),
                &mem.id,
            ));
        }
    }

    let selected = select_core_memories(db, project_id, &memories, &card_mem_ids, agent, query);
    if !selected.is_empty() {
        lines.push(ContextLine::new(
            1,
            i18n::text(locale, "memoryGraph.compactContext.coreHeader").to_string(),
        ));
        for (priority, mem) in selected {
            let palace = match (mem.wing.as_deref(), mem.room.as_deref()) {
                (Some(w), Some(r)) => format!("{w}/{r}"),
                _ => mem.source.clone(),
            };
            lines.push(ContextLine::memory(
                priority,
                format!("- [{palace}] {}", mem.fact.trim()),
                &mem.id,
            ));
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
            lines.push(ContextLine::new(
                2,
                i18n::format(
                    locale,
                    "memoryGraph.compactContext.keywords",
                    &[("items", &keywords.join(", "))],
                ),
            ));
        }
        let files: Vec<&ContextGraphNode> = graph
            .nodes
            .iter()
            .filter(|n| n.kind == "file")
            .take(10)
            .collect();
        if !files.is_empty() {
            let file_list = files.iter().map(|f| f.label.as_str()).collect::<Vec<_>>().join(", ");
            lines.push(ContextLine::new(
                2,
                i18n::format(
                    locale,
                    "memoryGraph.compactContext.activeFiles",
                    &[("items", &file_list)],
                ),
            ));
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
                lines.push(ContextLine::new(
                    1,
                    i18n::format(
                        locale,
                        "memoryGraph.compactContext.cardTouches",
                        &[("card", target_card), ("items", &related_files.join(", "))],
                    ),
                ));
            }
        }
        for opt in graph.optimizations.iter().take(2) {
            lines.push(ContextLine::new(3, format!("- [{}] {}", opt.kind, opt.message)));
        }
    }
    let tools = i18n::text(locale, "commandsExt.learning.contextTools");
    lines.push(ContextLine::new(0, tools.to_string()));
    let fitted = fit_context_lines(lines, max_chars, locale);
    let node_ids: Vec<String> = fitted.memory_ids.iter().map(|id| memory_node_id(id)).collect();
    let _ = db.record_context_usage(project_id, &node_ids, chrono::Utc::now().timestamp_millis());
    fitted.text
}
