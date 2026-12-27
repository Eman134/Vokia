use std::collections::HashSet;

use tauri::{AppHandle, Manager};

use crate::db::{
    artifact_id, ArtifactDetail, ArtifactDocument, Db, DbState, MemoryCategory, MemoryOriginType, NewProjectMemory, ProjectMemory, KIND_PLAN,
};
use crate::i18n::{self, Locale};
use crate::plan_proposal::{contains_plan_lot, contains_plan_ready};

use super::args::MemoryGraphSaveArgs;
use super::file_touches::normalize_graph_path_for_project;
use super::graph_model::{CONFIDENCE_ASSERTED, CONFIDENCE_INFERRED, CONFIDENCE_PINNED, NODE_PREFIXES, REL_ABOUT_CARD, REL_HAS_KEYWORD, REL_TOUCHES_FILE};
use super::graph_query::extract_domain_keywords;
use super::memories::{next_memory_id, now_millis_i64};
use super::super::memory_evidence::record_memory_evidence;

pub(super) fn is_noise_memory_fact(fact: &str) -> bool {
    let trimmed = fact.trim();
    if trimmed.chars().count() < 12 {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    let transient_markers = [
        "não respondeu em",
        "timed out",
        "exit code",
        "stack trace",
        "cargo test failed",
        "erro temporário",
        "tentando novamente",
    ];
    transient_markers.iter().any(|m| lower.contains(m))
        && !lower.contains("regra")
        && !lower.contains("sempre")
        && !lower.contains("nunca")
        && !lower.contains("arquitetura")
}

pub(super) fn token_jaccard_similarity(a: &str, b: &str) -> f32 {
    let norm = |s: &str| -> HashSet<String> {
        s.to_ascii_lowercase()
            .split(|c: char| !c.is_alphanumeric())
            .filter(|w| w.len() >= 3)
            .map(str::to_string)
            .collect()
    };
    let set_a = norm(a);
    let set_b = norm(b);
    if set_a.is_empty() || set_b.is_empty() {
        return 0.0;
    }
    let inter = set_a.intersection(&set_b).count() as f32;
    let union = set_a.union(&set_b).count() as f32;
    inter / union
}

pub(super) const MIN_KEYWORD_CHARS: usize = 3;
pub(super) const MAX_AUTO_KEYWORDS: usize = 4;
pub(super) const MAX_MEMORY_KEYWORDS: usize = 6;

pub(super) fn asserted_confidence(pinned: bool) -> f64 {
    if pinned {
        CONFIDENCE_PINNED
    } else {
        CONFIDENCE_ASSERTED
    }
}

pub(super) fn link_memory_graph_edges(
    db: &Db,
    args: &MemoryGraphSaveArgs,
    memory_id: &str,
    fact: &str,
    pinned: bool,
    now_ms: i64,
) -> Result<(), String> {
    let mem_node = format!("memory:{memory_id}");
    let asserted = asserted_confidence(pinned);
    let project_root = db.project(args.project_id).ok().map(|p| p.path);
    let link = |target: String, relation: &str, confidence: f64| {
        db.upsert_memory_edge(args.project_id, &mem_node, &target, relation, confidence, now_ms)
            .map_err(|e| e.to_string())
    };
    for path in args
        .files
        .iter()
        .filter_map(|raw| normalize_graph_path_for_project(raw, project_root.as_deref()))
    {
        link(format!("file:{path}"), REL_TOUCHES_FILE, asserted)?;
    }
    if let Some(cid) = args.card_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        link(format!("card:{cid}"), REL_ABOUT_CARD, asserted)?;
    }
    for relation in &args.relations {
        link(relation.to.trim().to_string(), relation.predicate.as_str(), asserted)?;
    }
    let mut keywords: Vec<(String, f64)> = Vec::new();
    for kw in args
        .keywords
        .iter()
        .map(|k| k.trim().to_lowercase())
        .filter(|k| k.chars().count() >= MIN_KEYWORD_CHARS)
    {
        if !keywords.iter().any(|(existing, _)| *existing == kw) {
            keywords.push((kw, asserted));
        }
    }
    for kw in extract_domain_keywords(fact, MAX_AUTO_KEYWORDS) {
        if !keywords.iter().any(|(existing, _)| *existing == kw) {
            keywords.push((kw, CONFIDENCE_INFERRED));
        }
    }
    for (kw, confidence) in keywords.into_iter().take(MAX_MEMORY_KEYWORDS) {
        link(format!("keyword:{kw}"), REL_HAS_KEYWORD, confidence)?;
    }
    Ok(())
}

// Valida antes de gravar: uma relação inválida não pode deixar o fato salvo pela metade.
pub(super) fn validate_memory_relations(db: &Db, args: &MemoryGraphSaveArgs, locale: Locale) -> Result<(), String> {
    for relation in &args.relations {
        let to = relation.to.trim();
        let Some(prefix) = NODE_PREFIXES.iter().find(|prefix| to.starts_with(*prefix)) else {
            return Err(i18n::format(locale, "memoryGraph.relationTargetInvalid", &[("to", to)]));
        };
        let rest = &to[prefix.len()..];
        if rest.trim().is_empty() {
            return Err(i18n::format(locale, "memoryGraph.relationTargetInvalid", &[("to", to)]));
        }
        if *prefix == "memory:" {
            let active = db
                .get_project_memory(args.project_id, rest)
                .map_err(|e| e.to_string())?
                .is_some_and(|m| m.is_active());
            if !active {
                return Err(i18n::format(locale, "memoryGraph.relationMemoryUnknown", &[("id", rest)]));
            }
        }
    }
    Ok(())
}

pub(super) const MEMORY_NODE_MAX_CHARS: usize = 320;

pub(super) fn compact_node_fact(raw: &str) -> String {
    let normalized: String = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if normalized.chars().count() <= MEMORY_NODE_MAX_CHARS {
        return normalized;
    }
    let clipped: String = normalized
        .chars()
        .take(MEMORY_NODE_MAX_CHARS.saturating_sub(1))
        .collect();
    format!("{clipped}…")
}

pub(super) const COPIED_EXCERPT_CHARS: usize = 80;
pub(super) const COPIED_EXCERPT_STEP: usize = 20;
pub(super) const PLAN_REFERENCE_TITLE_MAX_CHARS: usize = 120;
pub(super) const UNKNOWN_CARD_PLACEHOLDER: &str = "<card>";

pub(super) fn read_original_hint(artifact: &str) -> String {
    format!("artifact(op=\"read\", id=\"{artifact}\")")
}

// Plano e artefato têm fonte própria: a memória guarda só o ponteiro, senão a cópia envelhece e gasta contexto.
pub(crate) fn copied_source_refusal(
    db: &Db,
    project_id: i64,
    fact: &str,
    card_id: Option<&str>,
) -> Option<String> {
    let locale = i18n::locale_from_db(db);
    if contains_plan_ready(fact) || contains_plan_lot(fact) {
        let plan = artifact_id(
            card_id
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .unwrap_or(UNKNOWN_CARD_PLACEHOLDER),
        );
        let hint = read_original_hint(&plan);
        return Some(i18n::format(
            locale,
            "memoryGraph.save.copiedPlanRefusal",
            &[("plan", &plan), ("hint", &hint)],
        ));
    }
    let document = copied_document(db, project_id, fact)?;
    let hint = read_original_hint(&document.id);
    Some(i18n::format(
        locale,
        "memoryGraph.save.copiedArtifactRefusal",
        &[("id", &document.id), ("title", &document.title), ("hint", &hint)],
    ))
}

pub(super) fn normalized_for_copy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

// Janelas sobrepostas: qualquer trecho copiado com mais de COPIED_EXCERPT_CHARS + STEP chars contém uma delas inteira.
pub(super) fn copied_document(db: &Db, project_id: i64, fact: &str) -> Option<ArtifactDocument> {
    let chars: Vec<char> = normalized_for_copy(fact).chars().collect();
    if chars.len() < COPIED_EXCERPT_CHARS {
        return None;
    }
    let excerpts: Vec<String> = (0..=chars.len() - COPIED_EXCERPT_CHARS)
        .step_by(COPIED_EXCERPT_STEP)
        .map(|start| chars[start..start + COPIED_EXCERPT_CHARS].iter().collect())
        .collect();
    db.list_artifact_summaries(project_id)
        .ok()?
        .into_iter()
        .filter(|summary| summary.kind != KIND_PLAN)
        .filter_map(|summary| match db.get_artifact(project_id, &summary.id).ok()? {
            ArtifactDetail::Document(document) => Some(document),
            ArtifactDetail::Plan(_) => None,
        })
        .find(|document| {
            let body = normalized_for_copy(&document.body);
            excerpts.iter().any(|excerpt| body.contains(excerpt.as_str()))
        })
}

fn card_worktree_dir(db: &Db, project_id: i64, card_id: Option<&str>) -> Option<std::path::PathBuf> {
    let cid = card_id.map(str::trim).filter(|s| !s.is_empty())?;
    let card = db.read_card(project_id, cid).ok()?;
    let path = card.worktree_path.as_deref().map(str::trim).filter(|s| !s.is_empty())?;
    let dir = std::path::PathBuf::from(path);
    dir.is_dir().then_some(dir)
}

fn record_evidence_best_effort(
    db: &Db,
    project_id: i64,
    memory_id: &str,
    files: &[String],
    worktree: Option<&std::path::Path>,
    now_ms: i64,
) {
    if let Err(err) = record_memory_evidence(db, project_id, memory_id, files, worktree, now_ms) {
        crate::diagnostics::log_warn!("Aviso: falha ao gravar memory_evidence para {memory_id}: {err}");
    }
}

pub(crate) fn save_memory_graph_fact(
    db: &Db,
    args: MemoryGraphSaveArgs,
) -> Result<ProjectMemory, String> {
    let locale = i18n::locale_from_db(db);
    let compacted_fact = compact_node_fact(&args.fact);
    let fact = compacted_fact.as_str();
    if fact.is_empty() {
        return Err(i18n::text(locale, "memoryGraph.save.emptyFact").to_string());
    }
    if let Some(refusal) = copied_source_refusal(db, args.project_id, &args.fact, args.card_id.as_deref()) {
        return Err(refusal);
    }
    if is_noise_memory_fact(fact) {
        return Err(i18n::text(locale, "memoryGraph.save.noiseRefusal").to_string());
    }
    validate_memory_relations(db, &args, locale)?;
    let worktree = card_worktree_dir(db, args.project_id, args.card_id.as_deref());
    // Fail-closed: quando o projeto existe no disco e `files` foram informados, valida os caminhos
    // no repositório principal ou na worktree ativa do card.
    if !args.files.is_empty() {
        if let Ok(project) = db.project(args.project_id) {
            let root = std::path::Path::new(&project.path);
            if root.is_dir() {
                for raw in &args.files {
                    let Some(rel) = normalize_graph_path_for_project(raw, Some(&project.path)) else {
                        continue;
                    };
                    if rel.contains('*') {
                        continue;
                    }
                    let exists_in_root = root.join(&rel).exists();
                    let exists_in_wt = worktree.as_deref().is_some_and(|wt| wt.join(&rel).exists());
                    if !exists_in_root && !exists_in_wt {
                        return Err(i18n::format(
                            locale,
                            "memoryGraph.save.missingFile",
                            &[("path", &rel)],
                        ));
                    }
                }
            }
        }
    }

    let now_ms = now_millis_i64();
    let existing = db.list_project_memories(args.project_id).unwrap_or_default();

    // Deduplicação semântica: se já existe memória ativa muito parecida (>= 0.80), reforça arestas.
    if args.supersede_id.is_none() {
        if let Some(dup) = existing
            .iter()
            .filter(|m| m.is_active())
            .find(|m| token_jaccard_similarity(&m.fact, fact) >= 0.80)
        {
            let _ = db.touch_project_memory(args.project_id, &dup.id, now_ms);
            link_memory_graph_edges(db, &args, &dup.id, fact, dup.pinned, now_ms)?;
            record_evidence_best_effort(db, args.project_id, &dup.id, &args.files, worktree.as_deref(), now_ms);
            let _ = db.record_orchestration_event(
                args.project_id,
                "memory_reinforced",
                args.author.as_deref(),
                args.card_id.as_deref(),
                &format!(r#"{{"memoryId":"{}"}}"#, dup.id),
                now_ms,
            );
            return db
                .get_project_memory(args.project_id, &dup.id)
                .map_err(|e| e.to_string())?
                .ok_or_else(|| i18n::text(locale, "memoryGraph.save.notFound").to_string());
        }
    }

    insert_memory_graph_fact(db, &args, fact, now_ms)
}

pub(super) fn insert_memory_graph_fact(
    db: &Db,
    args: &MemoryGraphSaveArgs,
    fact: &str,
    now_ms: i64,
) -> Result<ProjectMemory, String> {
    let id = next_memory_id("mem", now_ms);
    let source = args
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("macro")
        .to_string();
    let pinned = source == "macro" || source == "arquitetura";
    db.insert_project_memory(&NewProjectMemory {
        id: &id,
        project_id: args.project_id,
        fact,
        source: &source,
        origin_type: MemoryOriginType::Auto,
        pinned,
        author: args.author.as_deref(),
        category: MemoryCategory::parse(&source),
        now_ms,
    })
    .map_err(|e| e.to_string())?;
    if args.wing.is_some() || args.room.is_some() {
        let _ = db.set_memory_palace_location(
            args.project_id,
            &id,
            args.wing.as_deref(),
            args.room.as_deref(),
        );
    }
    if let Some(old_id) = args.supersede_id.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let _ = db.supersede_project_memory(args.project_id, old_id, &id, now_ms);
    }
    let worktree = card_worktree_dir(db, args.project_id, args.card_id.as_deref());
    link_memory_graph_edges(db, args, &id, fact, pinned, now_ms)?;
    record_evidence_best_effort(db, args.project_id, &id, &args.files, worktree.as_deref(), now_ms);
    let _ = db.record_orchestration_event(
        args.project_id,
        "memory_saved",
        args.author.as_deref(),
        args.card_id.as_deref(),
        &format!(r#"{{"memoryId":"{id}","source":"{source}"}}"#),
        now_ms,
    );
    db.get_project_memory(args.project_id, &id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| i18n::text(i18n::locale_from_db(db), "memoryGraph.save.notFound").to_string())
}

pub(crate) fn memory_graph_save_exec(
    app: &AppHandle,
    args: MemoryGraphSaveArgs,
) -> Result<ProjectMemory, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    save_memory_graph_fact(db, args)
}
