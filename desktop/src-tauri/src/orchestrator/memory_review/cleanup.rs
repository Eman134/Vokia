use std::collections::HashSet;

use crate::commands::memory_evidence::memory_evidence_reports;
use crate::db::{
    Db, LearningSuggestion, NewLearningSuggestion, ProjectMemory, SkillScope, SuggestionKind, SuggestionOperation,
    SuggestionStatus,
};
use crate::i18n::{self, Locale};

use super::guard::next_id;

const MIN_SENDS_TO_REVIEW: u32 = 5;
const STALE_AFTER_DAYS: i64 = 45;
const MS_PER_DAY: i64 = 86_400_000;
const MAX_CLEANUP_PER_SCAN: usize = 20;

enum StaleReason {
    EvidenceChanged,
    NotUpdated { days: i64 },
}

// Memória que segue indo para agentes mas ficou velha (evidência mudou ou sem revisão há semanas) vira proposta de limpeza; nunca apaga sozinho.
pub fn propose_stale_memory_cleanup(db: &Db, project_id: i64, now_ms: i64) -> Result<usize, String> {
    let locale = i18n::locale_from_db(db);
    let memories = db.list_project_memories(project_id).map_err(|e| e.to_string())?;
    let candidates: Vec<&ProjectMemory> = memories
        .iter()
        .filter(|m| m.is_active() && !m.is_protected() && m.usage.sent_count >= MIN_SENDS_TO_REVIEW)
        .collect();
    if candidates.is_empty() {
        return Ok(0);
    }
    let ids: HashSet<&str> = candidates.iter().map(|m| m.id.as_str()).collect();
    let changed: HashSet<String> = memory_evidence_reports(db, project_id, &ids)
        .into_iter()
        .filter(|r| r.is_stale())
        .map(|r| r.memory_id)
        .collect();
    let already_pending = pending_forget_targets(db, project_id);
    let mut created = 0;
    for mem in candidates {
        if created >= MAX_CLEANUP_PER_SCAN || already_pending.contains(&mem.id) {
            continue;
        }
        let Some(reason) = stale_reason(mem, &changed, now_ms) else {
            continue;
        };
        insert_forget_suggestion(db, locale, mem, &reason, now_ms)?;
        created += 1;
    }
    Ok(created)
}

fn pending_forget_targets(db: &Db, project_id: i64) -> HashSet<String> {
    db.list_learning_suggestions(Some(project_id), Some(SuggestionStatus::Pending))
        .unwrap_or_default()
        .into_iter()
        .filter(|s: &LearningSuggestion| s.operation == SuggestionOperation::Forget)
        .filter_map(|s| s.target_memory_id)
        .collect()
}

fn stale_reason(mem: &ProjectMemory, changed: &HashSet<String>, now_ms: i64) -> Option<StaleReason> {
    if changed.contains(&mem.id) {
        return Some(StaleReason::EvidenceChanged);
    }
    let days = (now_ms - mem.updated_at) / MS_PER_DAY;
    (days >= STALE_AFTER_DAYS).then_some(StaleReason::NotUpdated { days })
}

fn insert_forget_suggestion(
    db: &Db,
    locale: Locale,
    mem: &ProjectMemory,
    reason: &StaleReason,
    now_ms: i64,
) -> Result<(), String> {
    let count = mem.usage.sent_count.to_string();
    let rationale = match reason {
        StaleReason::EvidenceChanged => i18n::format(locale, "memoryReview.cleanup.rationaleEvidence", &[("count", &count)]),
        StaleReason::NotUpdated { days } => i18n::format(
            locale,
            "memoryReview.cleanup.rationaleAge",
            &[("count", &count), ("days", &days.to_string())],
        ),
    };
    db.insert_learning_suggestion(&NewLearningSuggestion {
        id: &next_id("lsug", now_ms),
        project_id: mem.project_id,
        kind: SuggestionKind::Memory,
        operation: SuggestionOperation::Forget,
        status: SuggestionStatus::Pending,
        target_memory_id: Some(&mem.id),
        skill_slug: None,
        skill_scope: SkillScope::Project,
        title: i18n::text(locale, "memoryReview.suggestionTitleForget"),
        content: &mem.fact,
        previous_content: None,
        rationale: &rationale,
        category: Some(mem.category),
        source_agent: None,
        source_card_id: None,
        provider_id: None,
        model: None,
        now_ms,
    })
    .map_err(|e| e.to_string())
}
