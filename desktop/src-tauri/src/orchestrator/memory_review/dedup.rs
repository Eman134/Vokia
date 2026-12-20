use std::collections::HashSet;

use crate::commands::learning::stale_evidence_note;
use crate::commands::memory_evidence::memory_evidence_reports;
use crate::db::{
    Db,
    ProjectMemory,
};

pub(super) const MAX_MEMORY_OPS_PER_REVIEW: usize = 3;
pub(super) const GRAPH_PRECHECK_LIMIT: usize = 8;

pub(super) fn memory_significant_tokens(text: &str) -> HashSet<String> {
    const STOP_WORDS: &[&str] = &[
        "para", "como", "com", "sem", "que", "uma", "umas", "uns", "dos", "das", "nos", "nas",
        "pelo", "pela", "este", "esta", "isso", "quando", "onde", "sobre", "entre", "mais",
        "deve", "usar", "from", "with", "that", "this", "when", "into", "only", "must", "should",
    ];
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-')
        .filter(|tok| tok.chars().count() >= 4 && !STOP_WORDS.contains(tok))
        .map(str::to_string)
        .collect()
}

pub(super) fn is_semantically_duplicate_fact(candidate: &str, existing: &str) -> bool {
    let a = candidate.trim().to_lowercase();
    let b = existing.trim().to_lowercase();
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b || a.contains(&b) || b.contains(&a) {
        return true;
    }
    let ta = memory_significant_tokens(&a);
    let tb = memory_significant_tokens(&b);
    let denom = ta.len().min(tb.len());
    if denom < 3 {
        return false;
    }
    let shared = ta.intersection(&tb).count();
    (shared as f64) / (denom as f64) >= 0.60
}

pub(super) fn brief_graph_query_for_fact(fact: &str) -> String {
    let mut tokens: Vec<String> = memory_significant_tokens(fact).into_iter().collect();
    tokens.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
    tokens.truncate(5);
    tokens.join(" ")
}

// Fato cujo arquivo de evidência mudou ou sumiu é o principal candidato a update/forget: vai para o topo, marcado.
pub(super) fn stale_evidence_first(db: &Db, project_id: i64, memories: Vec<ProjectMemory>) -> Vec<ProjectMemory> {
    let reports = {
        let ids: HashSet<&str> = memories.iter().filter(|m| m.is_active()).map(|m| m.id.as_str()).collect();
        memory_evidence_reports(db, project_id, &ids)
    };
    let locale = crate::i18n::locale_from_db(db);
    let (mut stale, fresh): (Vec<ProjectMemory>, Vec<ProjectMemory>) = memories
        .into_iter()
        .map(|mut mem| {
            if let Some(items) = stale_evidence_note(locale, &mem.id, &reports) {
                let tag = crate::i18n::format(locale, "memoryGraph.reviewStaleTag", &[("items", &items)]);
                mem.fact = format!("{tag} {}", mem.fact);
            }
            mem
        })
        .partition(|mem| reports.iter().any(|r| r.memory_id == mem.id && r.is_stale()));
    stale.extend(fresh);
    stale
}

pub(super) fn fact_exists_in_memory_graph(
    db: &Db,
    project_id: i64,
    fact_text: &str,
    existing_memories: &[ProjectMemory],
) -> bool {
    let query = brief_graph_query_for_fact(fact_text);
    if !query.is_empty() {
        if let Ok(found) = db.search_project_memories(project_id, &query, GRAPH_PRECHECK_LIMIT) {
            if found
                .iter()
                .any(|m| is_semantically_duplicate_fact(fact_text, &m.fact))
            {
                return true;
            }
        }
    }
    existing_memories
        .iter()
        .any(|m| is_semantically_duplicate_fact(fact_text, &m.fact))
}

pub(super) fn is_relevant_memory_fact(fact_text: &str) -> bool {
    let trimmed = fact_text.trim();
    if trimmed.chars().count() < 12 || trimmed.split_whitespace().count() < 2 {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    const NOISE_PATTERNS: &[&str] = &[
        "não respondeu em",
        "timed out",
        "stack trace",
        "permission denied",
        "mklink",
        "worktree bloquead",
        ":\\users\\",
    ];
    !NOISE_PATTERNS.iter().any(|p| lower.contains(p))
}
