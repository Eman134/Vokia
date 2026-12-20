use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::commands::learning::copied_source_refusal;
use crate::db::{
    category_or_infer, Db, LearningSuggestion, MemoryOriginType, NewLearningSuggestion, NewProjectMemory,
    MemoryCategory, ProjectMemory, SkillScope, SuggestionKind, SuggestionOperation,
    SuggestionStatus, LEARNING_MODE_AUTO, LEARNING_MODE_OFF,
};
use crate::i18n::{self, Locale};

use super::dedup::{MAX_MEMORY_OPS_PER_REVIEW, fact_exists_in_memory_graph, is_relevant_memory_fact, is_semantically_duplicate_fact};
use super::guard::next_id;
use super::instructions::InstructionFiles;
use super::parse::{ParsedMemoryOp, ParsedReviewOutput, ParsedSkillSuggestion};
use super::skills::{ensure_valid_skill_markdown, skill_file_path, write_skill_file};

const MIN_FACT_CHARS: usize = 12;
const AUTO_REVIEW_SOURCE: &str = "auto-review";

pub struct ReviewTarget<'a> {
    pub db: &'a Db,
    pub project_id: i64,
    pub project_path: Option<&'a Path>,
    pub app_data_dir: Option<&'a Path>,
}

#[derive(Clone, Copy)]
pub struct ReviewProvenance<'a> {
    pub source_agent: Option<&'a str>,
    pub source_card_id: Option<&'a str>,
    pub provider_id: Option<&'a str>,
    pub model: Option<&'a str>,
    pub now_ms: i64,
}

struct SuggestionDraft<'a> {
    kind: SuggestionKind,
    operation: SuggestionOperation,
    target_memory_id: Option<&'a str>,
    skill_slug: Option<&'a str>,
    title: &'a str,
    content: &'a str,
    previous_content: Option<&'a str>,
    rationale: &'a str,
    category: Option<MemoryCategory>,
}

struct AcceptedMemoryOp<'a> {
    operation: SuggestionOperation,
    target_id: Option<&'a str>,
    fact: String,
    previous_fact: Option<String>,
    category: MemoryCategory,
}

// Persiste a revisão conforme o modo (`ask` sugere, `auto` aplica), sem nunca tocar em memória manual ou fixada.
pub fn persist_review_output(
    target: ReviewTarget<'_>,
    mode: &str,
    output: &ParsedReviewOutput,
    provenance: ReviewProvenance<'_>,
) -> Result<(usize, usize), String> {
    if mode == LEARNING_MODE_OFF {
        return Ok((0, 0));
    }
    let mut persister = ReviewPersister::load(target, mode == LEARNING_MODE_AUTO, provenance)?;
    for mem_op in &output.memories {
        if persister.accepted_memory_ops >= MAX_MEMORY_OPS_PER_REVIEW {
            break;
        }
        persister.memory_op(mem_op)?;
    }
    if let Some(skill) = &output.skill {
        persister.skill(skill)?;
    }
    Ok((persister.created_suggestions, persister.auto_applied))
}

struct ReviewPersister<'a> {
    target: ReviewTarget<'a>,
    provenance: ReviewProvenance<'a>,
    is_auto: bool,
    existing_memories: Vec<ProjectMemory>,
    instructions: InstructionFiles,
    pending_suggestions: Vec<LearningSuggestion>,
    seen_targets: HashSet<String>,
    accepted_facts: Vec<String>,
    accepted_memory_ops: usize,
    created_suggestions: usize,
    auto_applied: usize,
}

impl<'a> ReviewPersister<'a> {
    fn load(target: ReviewTarget<'a>, is_auto: bool, provenance: ReviewProvenance<'a>) -> Result<Self, String> {
        let existing_memories = target.db.list_project_memories(target.project_id).map_err(|e| e.to_string())?;
        let pending_suggestions = target
            .db
            .list_learning_suggestions(Some(target.project_id), Some(SuggestionStatus::Pending))
            .unwrap_or_default();
        let seen_targets = pending_suggestions.iter().filter_map(|s| s.target_memory_id.clone()).collect();
        Ok(Self {
            instructions: InstructionFiles::load(target.project_path),
            target,
            provenance,
            is_auto,
            existing_memories,
            pending_suggestions,
            seen_targets,
            accepted_facts: Vec::new(),
            accepted_memory_ops: 0,
            created_suggestions: 0,
            auto_applied: 0,
        })
    }

    fn memory_op(&mut self, mem_op: &ParsedMemoryOp) -> Result<(), String> {
        let Some(accepted) = self.accept_memory_op(mem_op) else {
            return Ok(());
        };
        if let Some(tid) = accepted.target_id {
            self.seen_targets.insert(tid.to_string());
        }
        self.accepted_facts.push(accepted.fact.clone());
        self.accepted_memory_ops += 1;

        let draft = SuggestionDraft {
            kind: SuggestionKind::Memory,
            operation: accepted.operation,
            target_memory_id: accepted.target_id,
            skill_slug: None,
            title: memory_suggestion_title(i18n::locale_from_db(self.target.db), accepted.operation),
            content: &accepted.fact,
            previous_content: accepted.previous_fact.as_deref(),
            rationale: mem_op.rationale.as_deref().unwrap_or(""),
            category: Some(accepted.category),
        };
        if !self.is_auto {
            return self.record(draft, SuggestionStatus::Pending);
        }
        if self.apply_memory(&accepted) {
            self.record(draft, SuggestionStatus::Applied)?;
        }
        Ok(())
    }

    fn accept_memory_op<'op>(&self, mem_op: &'op ParsedMemoryOp) -> Option<AcceptedMemoryOp<'op>> {
        let operation = match mem_op.op.trim().to_ascii_lowercase().as_str() {
            "add" => SuggestionOperation::Add,
            "update" => SuggestionOperation::Update,
            "forget" => SuggestionOperation::Forget,
            _ => return None,
        };
        let target_id = mem_op.id.as_deref().map(str::trim).filter(|s| !s.is_empty());
        if operation != SuggestionOperation::Add && !self.may_change_target(target_id?) {
            return None;
        }
        let previous_fact = target_id
            .and_then(|tid| self.existing_memories.iter().find(|m| m.id == tid))
            .map(|m| m.fact.as_str());
        let fact = mem_op
            .fact
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or(previous_fact)
            .unwrap_or("");
        if fact.chars().count() < MIN_FACT_CHARS {
            return None;
        }
        if operation != SuggestionOperation::Forget
            && (self.instructions.cover(fact)
                || copied_source_refusal(self.target.db, self.target.project_id, fact, self.provenance.source_card_id).is_some())
        {
            return None;
        }
        if operation == SuggestionOperation::Add && !self.is_new_relevant_fact(fact) {
            return None;
        }
        Some(AcceptedMemoryOp {
            operation,
            target_id,
            fact: fact.to_string(),
            previous_fact: previous_fact.map(str::to_string),
            category: category_or_infer(mem_op.category.as_deref(), "", fact),
        })
    }

    // Memória manual ou fixada nunca é alterada nem esquecida, e cada alvo recebe uma única sugestão.
    fn may_change_target(&self, target_id: &str) -> bool {
        !self.seen_targets.contains(target_id)
            && !self
                .existing_memories
                .iter()
                .find(|m| m.id == target_id)
                .is_some_and(ProjectMemory::is_protected)
    }

    fn is_new_relevant_fact(&self, fact: &str) -> bool {
        is_relevant_memory_fact(fact)
            && !fact_exists_in_memory_graph(self.target.db, self.target.project_id, fact, &self.existing_memories)
            && !self.accepted_facts.iter().any(|f| is_semantically_duplicate_fact(fact, f))
            && !self
                .pending_suggestions
                .iter()
                .filter(|s| s.kind == SuggestionKind::Memory && s.operation == SuggestionOperation::Add)
                .any(|s| is_semantically_duplicate_fact(fact, &s.content))
    }

    fn apply_memory(&self, accepted: &AcceptedMemoryOp<'_>) -> bool {
        let ReviewTarget { db, project_id, .. } = self.target;
        let now_ms = self.provenance.now_ms;
        let source = self.provenance.source_card_id.unwrap_or(AUTO_REVIEW_SOURCE);
        match (accepted.operation, accepted.target_id) {
            (SuggestionOperation::Add, _) => db
                .insert_project_memory(&NewProjectMemory {
                    id: &next_id("mem", now_ms),
                    project_id,
                    fact: &accepted.fact,
                    source,
                    origin_type: MemoryOriginType::Auto,
                    pinned: false,
                    author: self.provenance.source_agent,
                    category: Some(accepted.category),
                    now_ms,
                })
                .is_ok(),
            (SuggestionOperation::Update, Some(tid)) => db
                .update_project_memory_guarded(project_id, tid, &accepted.fact, source, now_ms)
                .unwrap_or(false),
            (SuggestionOperation::Forget, Some(tid)) => {
                db.delete_project_memory_guarded(project_id, tid).unwrap_or(false)
            }
            _ => false,
        }
    }

    fn skill(&mut self, skill: &ParsedSkillSuggestion) -> Result<(), String> {
        let slug = skill.slug.trim();
        let operation = if skill.op.trim().eq_ignore_ascii_case("update") {
            SuggestionOperation::Update
        } else {
            SuggestionOperation::Create
        };
        let locale = crate::i18n::locale_from_db(self.target.db);
        let valid_md = ensure_valid_skill_markdown(
            locale,
            slug,
            skill.title.as_deref(),
            skill.description.as_deref(),
            &skill.content,
        )?;
        let skill_path =
            skill_file_path(locale, slug, SkillScope::Project, self.target.project_path, self.target.app_data_dir);
        let existing_md = skill_path.as_ref().ok().and_then(|p| fs::read_to_string(p).ok());
        let draft = SuggestionDraft {
            kind: SuggestionKind::Skill,
            operation,
            target_memory_id: None,
            skill_slug: Some(slug),
            title: skill.title.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or(slug),
            content: &valid_md,
            previous_content: existing_md.as_deref(),
            rationale: skill.rationale.as_deref().unwrap_or(""),
            category: None,
        };
        if !self.is_auto {
            return self.record(draft, SuggestionStatus::Pending);
        }
        let Ok(path) = skill_path else {
            return Ok(());
        };
        write_skill_file(&path, &valid_md)?;
        self.record(draft, SuggestionStatus::Applied)
    }

    fn record(&mut self, draft: SuggestionDraft<'_>, status: SuggestionStatus) -> Result<(), String> {
        let ReviewProvenance { source_agent, source_card_id, provider_id, model, now_ms } = self.provenance;
        self.target
            .db
            .insert_learning_suggestion(&NewLearningSuggestion {
                id: &next_id("lsug", now_ms),
                project_id: self.target.project_id,
                kind: draft.kind,
                operation: draft.operation,
                status,
                target_memory_id: draft.target_memory_id,
                skill_slug: draft.skill_slug,
                skill_scope: SkillScope::Project,
                title: draft.title,
                content: draft.content,
                previous_content: draft.previous_content,
                rationale: draft.rationale,
                category: draft.category,
                source_agent,
                source_card_id,
                provider_id,
                model,
                now_ms,
            })
            .map_err(|e| e.to_string())?;
        if status == SuggestionStatus::Applied {
            self.auto_applied += 1;
        } else {
            self.created_suggestions += 1;
        }
        Ok(())
    }
}

fn memory_suggestion_title(locale: Locale, operation: SuggestionOperation) -> &'static str {
    let key = match operation {
        SuggestionOperation::Add => "memoryReview.suggestionTitleAdd",
        SuggestionOperation::Update => "memoryReview.suggestionTitleUpdate",
        SuggestionOperation::Forget => "memoryReview.suggestionTitleForget",
        SuggestionOperation::Create => "memoryReview.suggestionTitleCreate",
    };
    i18n::text(locale, key)
}
