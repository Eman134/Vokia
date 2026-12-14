use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{
    artifact_id, ArtifactDetail, ArtifactDocument, ArtifactSummary, BacklogItem, Db, DbState,
    LearningSuggestion, MemoryOriginType, NewProjectMemory, ProjectMemory, SkillScope,
    SuggestionStatus, TurnWorkStepsRecord, KIND_PLAN,
};
use crate::plan_proposal::{contains_plan_lot, contains_plan_ready};
use crate::events::VokiaEvent;
use super::graph_compact::{compact_graph, matching_node_ids, GraphCompaction};
use super::memory_evidence::{
    memory_evidence_reports, record_memory_evidence, EvidenceStatus, MemoryEvidenceReport,
};
use crate::i18n::{self, Locale};
use crate::orchestrator::memory_review::{
    apply_learning_suggestion_on_db, dismiss_learning_suggestion_on_db,
    run_memory_review_for_project, ReviewOutcome, ReviewTrigger,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunMemoryReviewArgs {
    pub project_id: i64,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub card_id: Option<String>,
    #[serde(default)]
    pub trigger: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ListLearningSuggestionsArgs {
    #[serde(default)]
    pub project_id: Option<i64>,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApplyLearningSuggestionArgs {
    pub id: String,
    #[serde(default)]
    pub scope: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DismissLearningSuggestionArgs {
    pub id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListProjectMemoriesArgs {
    pub project_id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GetContextGraphArgs {
    pub project_id: i64,
    #[serde(default)]
    pub compact: bool,
}

const REL_TOUCHES_FILE: &str = "touches_file";
const REL_ABOUT_CARD: &str = "about_card";
const REL_HAS_KEYWORD: &str = "has_keyword";
const REL_TASK_PATH: &str = "task_path";
const REL_CONFLICT_RISK: &str = "conflict_risk";
const REL_ARTIFACT_LINK: &str = "artifact_link";
const REL_SUPERSEDED_BY: &str = "superseded_by";
const REL_DEPENDS_ON: &str = "depends_on";
const REL_PART_OF: &str = "part_of";
const REL_CONTRADICTS: &str = "contradicts";
const REL_DECIDED_FOR: &str = "decided_for";

// Confiança à moda de claims: inferido por heurística < afirmado pelo agente < fato fixado (macro/arquitetura).
const CONFIDENCE_INFERRED: f64 = 0.5;
const CONFIDENCE_ASSERTED: f64 = 0.7;
const CONFIDENCE_PINNED: f64 = 0.85;

const NODE_PREFIXES: [&str; 4] = ["memory:", "file:", "card:", "keyword:"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryRelationKind {
    DependsOn,
    PartOf,
    Contradicts,
    DecidedFor,
}

impl MemoryRelationKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::DependsOn => REL_DEPENDS_ON,
            Self::PartOf => REL_PART_OF,
            Self::Contradicts => REL_CONTRADICTS,
            Self::DecidedFor => REL_DECIDED_FOR,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct MemoryRelationInput {
    pub to: String,
    pub predicate: MemoryRelationKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum QueryIntent {
    #[default]
    General,
    Why,
    Dependencies,
    Change,
}

impl QueryIntent {
    fn admits(self, relation: &str) -> bool {
        match self {
            Self::General => true,
            Self::Why => matches!(
                relation,
                REL_DECIDED_FOR | REL_CONTRADICTS | REL_SUPERSEDED_BY | REL_ABOUT_CARD
            ),
            Self::Dependencies => matches!(relation, REL_DEPENDS_ON | REL_PART_OF),
            Self::Change => matches!(
                relation,
                REL_TOUCHES_FILE | REL_TASK_PATH | REL_CONFLICT_RISK | REL_ARTIFACT_LINK | REL_DEPENDS_ON
            ),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryGraphQueryArgs {
    pub project_id: i64,
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub compact: bool,
    #[serde(default)]
    pub intent: QueryIntent,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryGraphSaveArgs {
    pub project_id: i64,
    pub fact: String,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub card_id: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub wing: Option<String>,
    #[serde(default)]
    pub room: Option<String>,
    #[serde(default)]
    pub supersede_id: Option<String>,
    #[serde(default)]
    pub keywords: Vec<String>,
    #[serde(default)]
    pub relations: Vec<MemoryRelationInput>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryGraphQueryResult {
    pub memories: Vec<ProjectMemory>,
    pub decisions: Vec<String>,
    pub keywords: Vec<String>,
    pub compact_context: String,
    pub nodes: Vec<ContextGraphNode>,
    pub edges: Vec<ContextGraphEdge>,
    pub optimizations: Vec<ContextGraphOptimization>,
    pub compaction: GraphCompaction,
    pub evidence: Vec<MemoryEvidenceReport>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextGraphNode {
    pub id: String,
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitle: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact_kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub card_id: Option<String>,
    #[serde(default)]
    pub agents: Vec<String>,
    #[serde(default)]
    pub card_ids: Vec<String>,
    pub conflict_risk: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<String>,
    #[serde(default)]
    pub superseded: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextGraphEdge {
    pub id: String,
    pub source: String,
    pub target: String,
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextGraphOptimization {
    pub id: String,
    pub kind: String,
    pub badge: String,
    pub message: String,
    #[serde(default)]
    pub files: Vec<String>,
    #[serde(default)]
    pub card_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextGraph {
    pub project_id: i64,
    pub nodes: Vec<ContextGraphNode>,
    pub edges: Vec<ContextGraphEdge>,
    pub optimizations: Vec<ContextGraphOptimization>,
    #[serde(default)]
    pub compaction: GraphCompaction,
    #[serde(default)]
    pub evidence: Vec<MemoryEvidenceReport>,
}

fn now_millis_i64() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

static MEMORY_ID_SEQ: AtomicU32 = AtomicU32::new(0);

// O sufixo sequencial evita colisão de chave quando dois fatos são salvos no mesmo milissegundo.
fn next_memory_id(prefix: &str, now_ms: i64) -> String {
    let seq = MEMORY_ID_SEQ.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{now_ms}-{seq}")
}

pub(crate) fn emit_learning_changed(app: &AppHandle, project_id: i64) {
    let db_state = app.state::<DbState>();
    let pending_count = db_state
        .db()
        .and_then(|db| db.count_pending_learning_suggestions(Some(project_id)).ok())
        .unwrap_or(0);
    let _ = crate::orchestrator::emit(
        app,
        VokiaEvent::LearningSuggestionsChanged {
            project_id,
            pending_count,
            new_count: 0,
        },
    );
}

pub(crate) async fn run_memory_review_exec(
    app: &AppHandle,
    args: RunMemoryReviewArgs,
) -> Result<ReviewOutcome, String> {
    let trigger = ReviewTrigger::parse(args.trigger.as_deref());
    run_memory_review_for_project(
        app,
        args.project_id,
        trigger,
        args.agent.as_deref(),
        args.card_id.as_deref(),
        None,
    )
    .await
}

pub(crate) fn list_learning_suggestions_exec(
    app: &AppHandle,
    args: ListLearningSuggestionsArgs,
) -> Result<Vec<LearningSuggestion>, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let status = args
        .status
        .as_deref()
        .and_then(SuggestionStatus::parse);
    db.list_learning_suggestions(args.project_id, status)
        .map_err(|e| e.to_string())
}

pub(crate) fn apply_learning_suggestion_exec(
    app: &AppHandle,
    args: ApplyLearningSuggestionArgs,
) -> Result<LearningSuggestion, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let existing = db
        .get_learning_suggestion(&args.id)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("Sugestão não encontrada: {}", args.id))?;
    let project_path = db
        .project(existing.project_id)
        .ok()
        .map(|p| PathBuf::from(p.path));
    let app_data_dir = app.path().app_data_dir().ok();
    let scope_override = args.scope.as_deref().map(SkillScope::parse);
    let updated = apply_learning_suggestion_on_db(
        db,
        &args.id,
        scope_override,
        project_path.as_deref(),
        app_data_dir.as_deref(),
        now_millis_i64(),
    )?;
    emit_learning_changed(app, updated.project_id);
    Ok(updated)
}

pub(crate) fn dismiss_learning_suggestion_exec(
    app: &AppHandle,
    args: DismissLearningSuggestionArgs,
) -> Result<LearningSuggestion, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let updated = dismiss_learning_suggestion_on_db(db, &args.id, now_millis_i64())?;
    emit_learning_changed(app, updated.project_id);
    Ok(updated)
}

pub(crate) fn list_project_memories_exec(
    app: &AppHandle,
    args: ListProjectMemoriesArgs,
) -> Result<Vec<ProjectMemory>, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    db.list_project_memories(args.project_id)
        .map_err(|e| e.to_string())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForgetProjectMemoryArgs {
    pub project_id: i64,
    pub memory_id: String,
}

pub(crate) fn forget_project_memory_exec(
    app: &AppHandle,
    args: ForgetProjectMemoryArgs,
) -> Result<bool, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let deleted = db
        .forget_project_memory(args.project_id, args.memory_id.trim())
        .map_err(|e| e.to_string())?;
    if deleted {
        emit_learning_changed(app, args.project_id);
    }
    Ok(deleted)
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProjectMemoryArgs {
    pub project_id: i64,
    pub fact: String,
    #[serde(default)]
    pub source: Option<String>,
}

pub(crate) fn save_project_memory_exec(
    app: &AppHandle,
    args: SaveProjectMemoryArgs,
) -> Result<ProjectMemory, String> {
    let fact = args.fact.trim();
    if fact.is_empty() {
        return Err("Informe o fato a salvar após /lembrar.".to_string());
    }
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let now_ms = now_millis_i64();
    let id = next_memory_id("mem-manual", now_ms);
    let source = args.source.as_deref().unwrap_or("comando /lembrar");
    db.insert_project_memory(&NewProjectMemory {
        id: &id,
        project_id: args.project_id,
        fact,
        source,
        origin_type: MemoryOriginType::Manual,
        pinned: true,
        author: Some("você"),
        now_ms,
    })
    .map_err(|e| e.to_string())?;
    emit_learning_changed(app, args.project_id);
    let (wing, room) = crate::db::learning::infer_wing_and_room(source, fact);
    Ok(ProjectMemory {
        id,
        project_id: args.project_id,
        fact: fact.to_string(),
        source: source.to_string(),
        origin_type: MemoryOriginType::Manual,
        pinned: true,
        author: Some("você".to_string()),
        valid_from: Some(now_ms),
        valid_until: None,
        superseded_by: None,
        wing: Some(wing),
        room: Some(room),
        created_at: now_ms,
        updated_at: now_ms,
    })
}

fn memory_graph_detail_of(db: &crate::db::Db) -> String {
    db.load_settings()
        .ok()
        .and_then(|s| s.get(crate::db::SETTING_MEMORY_GRAPH_DETAIL).cloned())
        .unwrap_or_else(|| "balanced".to_string())
}

pub(crate) fn get_context_graph_exec(
    app: &AppHandle,
    args: GetContextGraphArgs,
) -> Result<ContextGraph, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let graph = build_context_graph(db, args.project_id)?;
    let detail = memory_graph_detail_of(db);
    let should_compact = match detail.as_str() {
        "minimal" => true,
        "detailed" => false,
        _ => args.compact,
    };
    if !should_compact {
        return Ok(graph);
    }
    let focus: HashSet<String> = graph
        .nodes
        .iter()
        .filter(|node| node.kind == "card" && is_active_card_column(node.status.as_deref()))
        .map(|node| node.id.clone())
        .collect();
    let (nodes, edges, compaction) = compact_graph(graph.nodes, graph.edges, &focus);
    Ok(ContextGraph {
        nodes,
        edges,
        compaction,
        ..graph
    })
}

const MAX_WORK_STEPS_SCAN: usize = 80;
const MAX_FILE_NODES: usize = 16;
const MAX_ARTIFACT_NODES: usize = 10;

#[derive(Default)]
struct FileTouch {
    agents: BTreeSet<String>,
    card_ids: BTreeSet<String>,
    recency_rank: usize,
}

pub(crate) fn normalize_graph_path(raw: &str) -> Option<String> {
    let normalized = raw.trim().replace('\\', "/");
    let trimmed = normalized.trim_start_matches("./").trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn file_display_label(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    match parts.as_slice() {
        [] => path.to_string(),
        [single] => (*single).to_string(),
        [.., parent, file] if *parent == "api" || *parent == "src" || *parent == "db" => {
            format!("{parent}/{file}")
        }
        [.., file] => (*file).to_string(),
    }
}

fn extract_files_from_work_step_block(block: &str) -> Vec<String> {
    let mut files = Vec::new();
    for line in block.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("files (") {
            continue;
        }
        let Some((_, rest)) = trimmed.split_once("):") else {
            continue;
        };
        for entry in rest.split(',') {
            let entry = entry.trim();
            let raw_path = entry
                .strip_prefix("edit ")
                .or_else(|| entry.strip_prefix("create "))
                .or_else(|| entry.strip_prefix("delete "))
                .unwrap_or(entry);
            if let Some(path) = normalize_graph_path(raw_path) {
                files.push(path);
            }
        }
    }
    files
}

fn is_active_card_column(column: Option<&str>) -> bool {
    matches!(column, Some("In progress") | Some("In review"))
}

fn record_file_touch(
    map: &mut BTreeMap<String, FileTouch>,
    path: String,
    agent: Option<&str>,
    card_id: Option<&str>,
    rank: usize,
) {
    let entry = map.entry(path).or_insert_with(|| FileTouch {
        recency_rank: rank,
        ..FileTouch::default()
    });
    entry.recency_rank = entry.recency_rank.min(rank);
    if let Some(a) = agent.map(str::trim).filter(|s| !s.is_empty()) {
        entry.agents.insert(a.to_string());
    }
    if let Some(c) = card_id.map(str::trim).filter(|s| !s.is_empty()) {
        entry.card_ids.insert(c.to_string());
    }
}

fn collect_file_touches(
    work_steps: &[TurnWorkStepsRecord],
    active_cards: &[&BacklogItem],
) -> BTreeMap<String, FileTouch> {
    let mut touches = BTreeMap::new();
    for (idx, step) in work_steps.iter().enumerate() {
        for path in extract_files_from_work_step_block(&step.block) {
            record_file_touch(
                &mut touches,
                path,
                Some(step.agent.as_str()),
                step.card_id.as_deref(),
                idx,
            );
        }
    }
    let base_rank = work_steps.len();
    for (idx, card) in active_cards.iter().enumerate() {
        for micro in &card.micro {
            let agent = if micro.who.trim().is_empty() {
                card.who.as_str()
            } else {
                micro.who.as_str()
            };
            for raw_file in &micro.script.files {
                if let Some(path) = normalize_graph_path(raw_file) {
                    record_file_touch(
                        &mut touches,
                        path,
                        Some(agent),
                        Some(card.id.as_str()),
                        base_rank + idx,
                    );
                }
            }
        }
    }
    touches
}

fn artifact_mentions_file(artifact: &ArtifactSummary, file_path: &str, file_label: &str) -> bool {
    let needle_full = file_path.to_ascii_lowercase();
    let needle_label = file_label.to_ascii_lowercase();
    let needle_base = file_path
        .rsplit('/')
        .next()
        .unwrap_or(file_path)
        .to_ascii_lowercase();
    if needle_base.len() < 4 {
        return false;
    }
    let haystack = format!(
        "{} {} {}",
        artifact.title.to_ascii_lowercase(),
        artifact.summary.to_ascii_lowercase(),
        artifact.tags.join(" ").to_ascii_lowercase()
    );
    haystack.contains(&needle_full)
        || haystack.contains(&needle_label)
        || haystack.contains(&needle_base)
}

fn push_edge_unique(
    edges: &mut Vec<ContextGraphEdge>,
    seen: &mut HashSet<(String, String, String)>,
    source: &str,
    target: &str,
    kind: &str,
    label: Option<String>,
) {
    let key = (source.to_string(), target.to_string(), kind.to_string());
    if !seen.insert(key) {
        return;
    }
    let idx = edges.len() + 1;
    edges.push(ContextGraphEdge {
        id: format!("edge-{idx}"),
        source: source.to_string(),
        target: target.to_string(),
        kind: kind.to_string(),
        label,
    });
}

/// Monta o grafo de contexto do projeto a partir de cards ativos, passos recentes e artefatos.
pub(crate) fn build_context_graph(db: &Db, project_id: i64) -> Result<ContextGraph, String> {
    build_context_graph_with_focus(db, project_id, &[])
}

const MAX_RECENT_MEMORY_NODES: usize = 24;

// `focus` entra além das memórias recentes: sem isso um fato antigo e relevante nunca vira nó consultável.
fn build_context_graph_with_focus(
    db: &Db,
    project_id: i64,
    focus: &[ProjectMemory],
) -> Result<ContextGraph, String> {
    let backlog = db.list_backlog(project_id).map_err(|e| e.to_string())?;
    let (work_steps, _) = db
        .list_history_work_steps(project_id, None, None, MAX_WORK_STEPS_SCAN, 0)
        .map_err(|e| e.to_string())?;
    let artifacts = db
        .list_artifact_summaries(project_id)
        .map_err(|e| e.to_string())?;

    let active_cards: Vec<&BacklogItem> = backlog
        .items
        .iter()
        .filter(|item| is_active_card_column(item.column.as_deref()))
        .collect();
    let active_card_ids: HashSet<&str> = active_cards.iter().map(|c| c.id.as_str()).collect();

    let touches = collect_file_touches(&work_steps, &active_cards);
    let mut ranked_files: Vec<(String, FileTouch)> = touches.into_iter().collect();
    ranked_files.sort_by(|(pa, ta), (pb, tb)| {
        let ca = ta.card_ids.len() >= 2 || ta.agents.len() >= 2;
        let cb = tb.card_ids.len() >= 2 || tb.agents.len() >= 2;
        cb.cmp(&ca)
            .then_with(|| ta.recency_rank.cmp(&tb.recency_rank))
            .then_with(|| pa.cmp(pb))
    });
    ranked_files.truncate(MAX_FILE_NODES);

    let mut nodes = Vec::new();
    let mut edges = Vec::new();
    let mut seen_edges = HashSet::new();

    for card in &active_cards {
        nodes.push(ContextGraphNode {
            id: format!("card:{}", card.id),
            kind: "card".to_string(),
            label: card.id.clone(),
            subtitle: Some(card.title.clone()),
            path: None,
            status: card.column.clone(),
            artifact_kind: None,
            card_id: Some(card.id.clone()),
            agents: if card.who.trim().is_empty() {
                Vec::new()
            } else {
                vec![card.who.clone()]
            },
            card_ids: vec![card.id.clone()],
            conflict_risk: false,
            wing: None,
            room: None,
            superseded: false,
        });
    }

    let mut card_to_files: HashMap<String, Vec<String>> = HashMap::new();
    let mut conflict_files: Vec<(String, Vec<String>, Vec<String>)> = Vec::new();

    for (path, touch) in &ranked_files {
        let conflict_risk = touch.card_ids.len() >= 2 || touch.agents.len() >= 2;
        let file_node_id = format!("file:{path}");
        let label = file_display_label(path);
        let agents: Vec<String> = touch.agents.iter().cloned().collect();
        let card_ids: Vec<String> = touch.card_ids.iter().cloned().collect();

        nodes.push(ContextGraphNode {
            id: file_node_id.clone(),
            kind: "file".to_string(),
            label,
            subtitle: Some(path.clone()),
            path: Some(path.clone()),
            status: None,
            artifact_kind: None,
            card_id: card_ids.first().cloned(),
            agents: agents.clone(),
            card_ids: card_ids.clone(),
            conflict_risk,
            wing: None,
            room: None,
            superseded: false,
        });

        for cid in &card_ids {
            card_to_files
                .entry(cid.clone())
                .or_default()
                .push(path.clone());
            if active_card_ids.contains(cid.as_str()) {
                let card_node_id = format!("card:{cid}");
                let edge_kind = if conflict_risk {
                    REL_CONFLICT_RISK
                } else {
                    REL_TASK_PATH
                };
                push_edge_unique(
                    &mut edges,
                    &mut seen_edges,
                    &card_node_id,
                    &file_node_id,
                    edge_kind,
                    Some(cid.clone()),
                );
            }
        }

        if conflict_risk {
            conflict_files.push((path.clone(), agents, card_ids));
        }
    }

    let mut linked_file_ids: HashSet<String> = HashSet::new();
    for art in artifacts.iter().take(MAX_ARTIFACT_NODES) {
        let art_node_id = format!("artifact:{}", art.id);
        nodes.push(ContextGraphNode {
            id: art_node_id.clone(),
            kind: "artifact".to_string(),
            label: art.title.clone(),
            subtitle: if art.summary.trim().is_empty() {
                None
            } else {
                Some(art.summary.clone())
            },
            path: None,
            status: None,
            artifact_kind: Some(art.kind.clone()),
            card_id: art.item_id.clone(),
            agents: art.author.clone().into_iter().collect(),
            card_ids: art.item_id.clone().into_iter().collect(),
            conflict_risk: false,
            wing: None,
            room: None,
            superseded: false,
        });

        if let Some(item_id) = art.item_id.as_deref() {
            if active_card_ids.contains(item_id) {
                push_edge_unique(
                    &mut edges,
                    &mut seen_edges,
                    &art_node_id,
                    &format!("card:{item_id}"),
                    REL_ARTIFACT_LINK,
                    None,
                );
            }
            if let Some(files) = card_to_files.get(item_id) {
                for path in files {
                    let file_node_id = format!("file:{path}");
                    linked_file_ids.insert(file_node_id.clone());
                    push_edge_unique(
                        &mut edges,
                        &mut seen_edges,
                        &art_node_id,
                        &file_node_id,
                        REL_ARTIFACT_LINK,
                        None,
                    );
                }
            }
        }

        for (path, _) in &ranked_files {
            let label = file_display_label(path);
            if artifact_mentions_file(art, path, &label) {
                let file_node_id = format!("file:{path}");
                linked_file_ids.insert(file_node_id.clone());
                push_edge_unique(
                    &mut edges,
                    &mut seen_edges,
                    &art_node_id,
                    &file_node_id,
                    REL_ARTIFACT_LINK,
                    None,
                );
            }
        }
    }

    let mut optimizations = Vec::new();
    for (idx, (path, agents, card_ids)) in conflict_files.iter().take(2).enumerate() {
        let who = if agents.is_empty() {
            "Múltiplos fluxos".to_string()
        } else {
            agents.join(" e ")
        };
        let cards_text = if card_ids.is_empty() {
            "as tarefas ativas".to_string()
        } else {
            card_ids.join(" e ")
        };
        optimizations.push(ContextGraphOptimization {
            id: format!("opt-conflict-{}", idx + 1),
            kind: "conflict".to_string(),
            badge: "conflito".to_string(),
            message: format!(
                "{who} tocam {path} em {cards_text}. Coordenar as alterações evita retrabalho."
            ),
            files: vec![path.clone()],
            card_ids: card_ids.clone(),
        });
    }

    if let Some((card_id, files)) = card_to_files
        .iter()
        .filter(|(cid, files)| active_card_ids.contains(cid.as_str()) && !files.is_empty())
        .max_by_key(|(_, files)| files.len())
    {
        let count = files.len();
        optimizations.push(ContextGraphOptimization {
            id: "opt-context-1".to_string(),
            kind: "context".to_string(),
            badge: "contexto".to_string(),
            message: format!(
                "Para {card_id} bastam {count} arquivo(s) do caminho marcado, sem carregar o repositório inteiro."
            ),
            files: files.clone(),
            card_ids: vec![card_id.clone()],
        });
    }

    let unlinked_files: Vec<String> = ranked_files
        .iter()
        .filter(|(path, _)| !linked_file_ids.contains(&format!("file:{path}")))
        .map(|(path, _)| path.clone())
        .collect();
    if !unlinked_files.is_empty() && !ranked_files.is_empty() {
        let count = unlinked_files.len();
        optimizations.push(ContextGraphOptimization {
            id: "opt-artifact-1".to_string(),
            kind: "artifact".to_string(),
            badge: "artefato".to_string(),
            message: format!(
                "{count} arquivo(s) ativo(s) ainda sem artefato vinculado no grafo. Registrar decisão ou spec reduz leitura repetida."
            ),
            files: unlinked_files.into_iter().take(4).collect(),
            card_ids: Vec::new(),
        });
    }

    if let Some((path, _, card_ids)) = conflict_files.first() {
        if card_ids.len() >= 2 {
            optimizations.push(ContextGraphOptimization {
                id: "opt-order-1".to_string(),
                kind: "order".to_string(),
                badge: "ordem".to_string(),
                message: format!(
                    "{} depende de {path}, também tocado por {}. Concluir {} primeiro reduz conflitos de merge.",
                    card_ids[1], card_ids[0], card_ids[0]
                ),
                files: vec![path.clone()],
                card_ids: card_ids.clone(),
            });
        }
    }

    let memories = db.list_project_memories(project_id).unwrap_or_default();
    let mut active_memories: Vec<&ProjectMemory> = memories
        .iter()
        .filter(|m| m.is_active())
        .take(MAX_RECENT_MEMORY_NODES)
        .collect();
    for mem in focus {
        if !active_memories.iter().any(|m| m.id == mem.id) {
            active_memories.push(mem);
        }
    }
    let mut keyword_freq: HashMap<String, Vec<String>> = HashMap::new();
    for mem in &active_memories {
        let node = memory_graph_node(mem);
        let mem_node_id = node.id.clone();
        nodes.push(node);
        for kw in extract_domain_keywords(&mem.fact, 4) {
            keyword_freq.entry(kw).or_default().push(mem_node_id.clone());
        }
    }
    for card in &active_cards {
        let card_node_id = format!("card:{}", card.id);
        for kw in extract_domain_keywords(&card.title, 3) {
            keyword_freq.entry(kw).or_default().push(card_node_id.clone());
        }
    }
    for art in artifacts.iter().take(MAX_ARTIFACT_NODES) {
        let art_node_id = format!("artifact:{}", art.id);
        let art_text = format!("{} {}", art.title, art.summary);
        for kw in extract_domain_keywords(&art_text, 3) {
            keyword_freq.entry(kw).or_default().push(art_node_id.clone());
        }
    }

    let mut ranked_keywords: Vec<(String, Vec<String>)> = keyword_freq.into_iter().collect();
    ranked_keywords.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
    for (kw, linked_sources) in ranked_keywords.into_iter().take(12) {
        let kw_node_id = format!("keyword:{kw}");
        nodes.push(ContextGraphNode {
            id: kw_node_id.clone(),
            kind: "keyword".to_string(),
            label: kw.clone(),
            subtitle: Some(format!("Palavra-chave conectando {} item(ns)", linked_sources.len())),
            path: None,
            status: None,
            artifact_kind: None,
            card_id: None,
            agents: Vec::new(),
            card_ids: Vec::new(),
            conflict_risk: false,
            wing: None,
            room: None,
            superseded: false,
        });
        for src in linked_sources {
            push_edge_unique(
                &mut edges,
                &mut seen_edges,
                &src,
                &kw_node_id,
                REL_HAS_KEYWORD,
                None,
            );
        }
    }

    if let Ok(mem_edges) = db.list_memory_edges(project_id) {
        let mut existing_node_ids: HashSet<String> = nodes.iter().map(|n| n.id.clone()).collect();
        let active_by_node: HashMap<String, &ProjectMemory> = memories
            .iter()
            .filter(|m| m.is_active())
            .map(|m| (format!("memory:{}", m.id), m))
            .collect();
        for edge in mem_edges {
            // Arquivos e memórias ligados a um nó já presente entram também, para a relação afirmada não sumir do grafo.
            for (endpoint, other) in [(&edge.target_node, &edge.source_node), (&edge.source_node, &edge.target_node)] {
                if existing_node_ids.contains(endpoint) || !existing_node_ids.contains(other) {
                    continue;
                }
                let node = if let Some(path) = endpoint.strip_prefix("file:") {
                    Some(bare_file_node(path))
                } else {
                    active_by_node.get(endpoint).map(|mem| memory_graph_node(mem))
                };
                if let Some(node) = node {
                    existing_node_ids.insert(node.id.clone());
                    nodes.push(node);
                }
            }
            if edge.target_node.starts_with("keyword:") && !existing_node_ids.contains(&edge.target_node) {
                let kw = edge.target_node.trim_start_matches("keyword:").to_string();
                existing_node_ids.insert(edge.target_node.clone());
                nodes.push(ContextGraphNode {
                    id: edge.target_node.clone(),
                    kind: "keyword".to_string(),
                    label: kw,
                    subtitle: Some("Palavra-chave registrada".to_string()),
                    path: None,
                    status: None,
                    artifact_kind: None,
                    card_id: None,
                    agents: Vec::new(),
                    card_ids: Vec::new(),
                    conflict_risk: false,
                    wing: None,
                    room: None,
                    superseded: false,
                });
            }
            if existing_node_ids.contains(&edge.source_node)
                && existing_node_ids.contains(&edge.target_node)
            {
                push_edge_unique(
                    &mut edges,
                    &mut seen_edges,
                    &edge.source_node,
                    &edge.target_node,
                    &edge.relation,
                    Some(edge.relation.clone()),
                );
            }
        }
    }

    let lang = db
        .load_settings()
        .ok()
        .and_then(|s| s.get("app_language").cloned())
        .unwrap_or_else(|| "pt-BR".to_string());
    append_default_vokia_tools(&mut nodes, &mut edges, &mut seen_edges, &lang);

    let memory_ids: HashSet<&str> = nodes
        .iter()
        .filter_map(|n| n.id.strip_prefix("memory:"))
        .collect();
    let evidence = memory_evidence_reports(db, project_id, &memory_ids);

    Ok(ContextGraph {
        project_id,
        nodes,
        edges,
        optimizations,
        compaction: GraphCompaction::default(),
        evidence,
    })
}

const MEMORY_LABEL_MAX_CHARS: usize = 54;

fn memory_graph_node(mem: &ProjectMemory) -> ContextGraphNode {
    let is_decision = matches!(
        mem.source.to_ascii_lowercase().as_str(),
        "decisao" | "decisão" | "arquitetura"
    );
    let kind = if is_decision { "decision" } else { "memory" };
    let label: String = if mem.fact.chars().count() > MEMORY_LABEL_MAX_CHARS {
        let clipped: String = mem.fact.chars().take(MEMORY_LABEL_MAX_CHARS - 1).collect();
        format!("{clipped}…")
    } else {
        mem.fact.clone()
    };
    let wing_room = match (mem.wing.as_deref(), mem.room.as_deref()) {
        (Some(w), Some(r)) => format!("{w} · {r}"),
        (Some(w), None) => w.to_string(),
        _ => mem.source.clone(),
    };
    ContextGraphNode {
        id: format!("memory:{}", mem.id),
        kind: kind.to_string(),
        label,
        subtitle: Some(format!("{wing_room} — {}", mem.fact)),
        path: None,
        status: Some(mem.source.clone()),
        artifact_kind: None,
        card_id: None,
        agents: mem.author.clone().into_iter().collect(),
        card_ids: Vec::new(),
        conflict_risk: false,
        wing: mem.wing.clone(),
        room: mem.room.clone(),
        superseded: !mem.is_active(),
    }
}

fn bare_file_node(path: &str) -> ContextGraphNode {
    ContextGraphNode {
        id: format!("file:{path}"),
        kind: "file".to_string(),
        label: file_display_label(path),
        subtitle: Some(path.to_string()),
        path: Some(path.to_string()),
        status: None,
        artifact_kind: None,
        card_id: None,
        agents: Vec::new(),
        card_ids: Vec::new(),
        conflict_risk: false,
        wing: None,
        room: None,
        superseded: false,
    }
}

fn append_default_vokia_tools(
    nodes: &mut Vec<ContextGraphNode>,
    edges: &mut Vec<ContextGraphEdge>,
    seen_edges: &mut HashSet<(String, String, String)>,
    lang: &str,
) {
    let is_en = lang.to_ascii_lowercase().starts_with("en");
    const HUB_ID: &str = "keyword:vokia-tools";
    const TOOL_NODE_PREFIX: &str = "vokia-tool:";
    if !nodes.iter().any(|n| n.id == HUB_ID) {
        nodes.push(ContextGraphNode {
            id: HUB_ID.to_string(),
            kind: "keyword".to_string(),
            label: "Vokia Tools".to_string(),
            subtitle: Some(if is_en {
                "Built-in Vokia tools and default instructions".to_string()
            } else {
                "Ferramentas nativas e instruções padrão do Vokia".to_string()
            }),
            path: None,
            status: Some("default".to_string()),
            artifact_kind: None,
            card_id: None,
            agents: Vec::new(),
            card_ids: Vec::new(),
            conflict_risk: false,
            wing: Some("vokia-tools".to_string()),
            room: Some("instructions".to_string()),
            superseded: false,
        });
    }

    // Catálogo real do MCP: cada ferramenta vira um nó com a descrição publicada, sem lista paralela para desatualizar.
    for definition in crate::mcp::tools::definitions(crate::i18n::resolve_locale(Some(lang))) {
        let (Some(name), Some(description)) = (definition["name"].as_str(), definition["description"].as_str()) else {
            continue;
        };
        let id = format!("{TOOL_NODE_PREFIX}{name}");
        if !nodes.iter().any(|n| n.id == id) {
            nodes.push(ContextGraphNode {
                id: id.clone(),
                kind: "memory".to_string(),
                label: name.to_string(),
                subtitle: Some(description.to_string()),
                path: None,
                status: Some("default".to_string()),
                artifact_kind: None,
                card_id: None,
                agents: Vec::new(),
                card_ids: Vec::new(),
                conflict_risk: false,
                wing: Some("vokia-tools".to_string()),
                room: Some("instructions".to_string()),
                superseded: false,
            });
        }
        push_edge_unique(edges, seen_edges, &id, HUB_ID, REL_HAS_KEYWORD, None);
    }
}

#[tauri::command]
pub async fn run_memory_review(
    app: AppHandle,
    args: RunMemoryReviewArgs,
) -> Result<ReviewOutcome, String> {
    run_memory_review_exec(&app, args).await
}

#[tauri::command]
pub fn list_learning_suggestions(
    app: AppHandle,
    args: Option<ListLearningSuggestionsArgs>,
) -> Result<Vec<LearningSuggestion>, String> {
    list_learning_suggestions_exec(&app, args.unwrap_or_default())
}

#[tauri::command]
pub fn apply_learning_suggestion(
    app: AppHandle,
    args: ApplyLearningSuggestionArgs,
) -> Result<LearningSuggestion, String> {
    apply_learning_suggestion_exec(&app, args)
}

#[tauri::command]
pub fn dismiss_learning_suggestion(
    app: AppHandle,
    args: DismissLearningSuggestionArgs,
) -> Result<LearningSuggestion, String> {
    dismiss_learning_suggestion_exec(&app, args)
}

#[tauri::command]
pub fn list_project_memories(
    app: AppHandle,
    args: ListProjectMemoriesArgs,
) -> Result<Vec<ProjectMemory>, String> {
    list_project_memories_exec(&app, args)
}

#[tauri::command]
pub fn save_project_memory(
    app: AppHandle,
    args: SaveProjectMemoryArgs,
) -> Result<ProjectMemory, String> {
    save_project_memory_exec(&app, args)
}

#[tauri::command]
pub fn forget_project_memory(
    app: AppHandle,
    args: ForgetProjectMemoryArgs,
) -> Result<bool, String> {
    forget_project_memory_exec(&app, args)
}

fn extract_domain_keywords(text: &str, max: usize) -> Vec<String> {
    const STOPWORDS: &[&str] = &[
        "para", "como", "com", "sem", "uma", "uns", "umas", "que", "por", "mais", "menos",
        "sobre", "entre", "após", "antes", "quando", "onde", "qual", "quais", "esse", "essa",
        "isso", "isto", "este", "esta", "aqui", "ali", "tudo", "nada", "cada", "deve", "devem",
        "pode", "podem", "fazer", "feito", "sendo", "será", "foram", "tem", "ter", "tinha",
        "this", "that", "with", "from", "into", "when", "where", "should", "must", "will",
        "the", "and", "for", "are", "was", "were", "have", "has", "not", "but", "use",
    ];
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-') {
        let kw = raw.trim_matches(|c: char| c == '-' || c == '_').to_lowercase();
        if kw.chars().count() < 4 || kw.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if STOPWORDS.contains(&kw.as_str()) {
            continue;
        }
        if seen.insert(kw.clone()) {
            out.push(kw);
            if out.len() >= max {
                break;
            }
        }
    }
    out
}

const MAX_COMPACT_DECISIONS: usize = 6;
const MAX_COMPACT_KEYWORDS: usize = 10;
const MAX_COMPACT_MEMORIES: usize = 5;
const MAX_COMPACT_FILES: usize = 8;
const MAX_QUERY_LIMIT: usize = 50;
const DEFAULT_QUERY_LIMIT: usize = 12;
// O segundo salto só segue arestas afirmadas ou reforçadas e nunca atravessa palavra-chave, senão um hub puxa meio grafo.
const HOP2_MIN_STRENGTH: f64 = CONFIDENCE_ASSERTED;
const MAX_HOP2_NODES: usize = 16;

pub(crate) fn stale_evidence_note(locale: Locale, memory_id: &str, evidence: &[MemoryEvidenceReport]) -> Option<String> {
    let items: Vec<String> = evidence
        .iter()
        .filter(|report| report.memory_id == memory_id && report.is_stale())
        .map(|report| {
            let status_key = match report.status {
                EvidenceStatus::Missing => "memoryGraph.evidence.missing",
                _ => "memoryGraph.evidence.changed",
            };
            format!("{}: {}", report.path, i18n::text(locale, status_key))
        })
        .collect();
    (!items.is_empty()).then(|| items.join(", "))
}

fn summarize_query_subgraph(
    locale: Locale,
    memories: &[ProjectMemory],
    nodes: &[ContextGraphNode],
    evidence: &[MemoryEvidenceReport],
) -> (Vec<String>, Vec<String>, String) {
    let decisions: Vec<String> = nodes
        .iter()
        .filter(|n| n.kind == "decision")
        .map(|n| n.subtitle.clone().unwrap_or_else(|| n.label.clone()))
        .take(MAX_COMPACT_DECISIONS)
        .collect();
    let keywords: Vec<String> = nodes
        .iter()
        .filter(|n| n.kind == "keyword")
        .map(|n| n.label.clone())
        .take(MAX_COMPACT_KEYWORDS)
        .collect();
    let section = |key: &str, items: String| i18n::format(locale, key, &[("items", &items)]);
    let mut parts = Vec::new();
    if !decisions.is_empty() {
        parts.push(section("memoryGraph.compact.decisions", decisions.join(" | ")));
    }
    if !keywords.is_empty() {
        parts.push(section("memoryGraph.compact.keywords", keywords.join(", ")));
    }
    if !memories.is_empty() {
        let mems: Vec<String> = memories
            .iter()
            .take(MAX_COMPACT_MEMORIES)
            .map(|m| match stale_evidence_note(locale, &m.id, evidence) {
                Some(items) => format!(
                    "{} ({})",
                    m.fact,
                    i18n::format(locale, "memoryGraph.compact.staleEvidence", &[("items", &items)])
                ),
                None => m.fact.clone(),
            })
            .collect();
        parts.push(section("memoryGraph.compact.memories", mems.join(" | ")));
    }
    let files: Vec<&str> = nodes
        .iter()
        .filter(|n| n.kind == "file")
        .map(|n| n.path.as_deref().unwrap_or(n.label.as_str()))
        .take(MAX_COMPACT_FILES)
        .collect();
    if !files.is_empty() {
        parts.push(section("memoryGraph.compact.files", files.join(", ")));
    }
    (decisions, keywords, parts.join("\n"))
}

type EdgeKey = (String, String, String);

fn stored_edge_strengths(db: &Db, project_id: i64) -> HashMap<EdgeKey, f64> {
    db.list_memory_edges(project_id)
        .unwrap_or_default()
        .into_iter()
        .map(|edge| {
            let strength = edge.strength();
            ((edge.source_node, edge.target_node, edge.relation), strength)
        })
        .collect()
}

fn subgraph_node_ids(
    edges: &[ContextGraphEdge],
    seeds: &HashSet<String>,
    intent: QueryIntent,
    strengths: &HashMap<EdgeKey, f64>,
) -> HashSet<String> {
    let admitted: Vec<(&ContextGraphEdge, f64)> = edges
        .iter()
        .filter(|edge| intent.admits(&edge.kind))
        .map(|edge| {
            let key = (edge.source.clone(), edge.target.clone(), edge.kind.clone());
            (edge, strengths.get(&key).copied().unwrap_or(CONFIDENCE_INFERRED))
        })
        .collect();
    let mut hop1 = seeds.clone();
    for (edge, _) in &admitted {
        if seeds.contains(&edge.source) {
            hop1.insert(edge.target.clone());
        }
        if seeds.contains(&edge.target) {
            hop1.insert(edge.source.clone());
        }
    }
    let mut hop2: HashMap<String, f64> = HashMap::new();
    for (edge, strength) in &admitted {
        if *strength < HOP2_MIN_STRENGTH {
            continue;
        }
        for (from, to) in [(&edge.source, &edge.target), (&edge.target, &edge.source)] {
            if hop1.contains(from) && !seeds.contains(from) && !from.starts_with("keyword:") && !hop1.contains(to) {
                let best = hop2.entry(to.clone()).or_insert(0.0);
                *best = best.max(*strength);
            }
        }
    }
    let mut ranked_hop2: Vec<(String, f64)> = hop2.into_iter().collect();
    ranked_hop2.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    hop1.extend(ranked_hop2.into_iter().take(MAX_HOP2_NODES).map(|(id, _)| id));
    hop1
}

pub(crate) fn query_memory_graph(
    db: &Db,
    project_id: i64,
    query: &str,
    limit: usize,
    intent: QueryIntent,
) -> Result<MemoryGraphQueryResult, String> {
    let locale = i18n::locale_from_db(db);
    let cap = limit.clamp(1, MAX_QUERY_LIMIT);
    let memories = db
        .search_project_memories(project_id, query, cap)
        .map_err(|e| e.to_string())?;
    let memory_ids: HashSet<&str> = memories.iter().map(|m| m.id.as_str()).collect();
    let evidence = memory_evidence_reports(db, project_id, &memory_ids);
    let graph = build_context_graph_with_focus(db, project_id, &memories)?;
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        let (decisions, keywords, compact_context) =
            summarize_query_subgraph(locale, &memories, &graph.nodes, &evidence);
        return Ok(MemoryGraphQueryResult {
            memories,
            decisions,
            keywords,
            compact_context,
            nodes: graph.nodes,
            edges: graph.edges,
            optimizations: graph.optimizations,
            compaction: GraphCompaction::default(),
            evidence,
        });
    }
    let mut seeds = matching_node_ids(&graph.nodes, &needle);
    seeds.extend(memories.iter().map(|m| format!("memory:{}", m.id)));
    let strengths = stored_edge_strengths(db, project_id);
    let included = subgraph_node_ids(&graph.edges, &seeds, intent, &strengths);
    let nodes: Vec<ContextGraphNode> = graph
        .nodes
        .into_iter()
        .filter(|n| included.contains(&n.id))
        .collect();
    let edges = graph
        .edges
        .into_iter()
        .filter(|e| intent.admits(&e.kind) && included.contains(&e.source) && included.contains(&e.target))
        .collect();
    let (decisions, keywords, compact_context) =
        summarize_query_subgraph(locale, &memories, &nodes, &evidence);
    Ok(MemoryGraphQueryResult {
        memories,
        decisions,
        keywords,
        compact_context,
        nodes,
        edges,
        optimizations: graph.optimizations,
        compaction: GraphCompaction::default(),
        evidence,
    })
}

fn is_noise_memory_fact(fact: &str) -> bool {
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

fn token_jaccard_similarity(a: &str, b: &str) -> f32 {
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

const MIN_KEYWORD_CHARS: usize = 3;
const MAX_AUTO_KEYWORDS: usize = 4;
const MAX_MEMORY_KEYWORDS: usize = 6;

fn asserted_confidence(pinned: bool) -> f64 {
    if pinned {
        CONFIDENCE_PINNED
    } else {
        CONFIDENCE_ASSERTED
    }
}

fn link_memory_graph_edges(
    db: &Db,
    args: &MemoryGraphSaveArgs,
    memory_id: &str,
    fact: &str,
    pinned: bool,
    now_ms: i64,
) -> Result<(), String> {
    let mem_node = format!("memory:{memory_id}");
    let asserted = asserted_confidence(pinned);
    let link = |target: String, relation: &str, confidence: f64| {
        db.upsert_memory_edge(args.project_id, &mem_node, &target, relation, confidence, now_ms)
            .map_err(|e| e.to_string())
    };
    for path in args.files.iter().filter_map(|raw| normalize_graph_path(raw)) {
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
fn validate_memory_relations(db: &Db, args: &MemoryGraphSaveArgs, locale: Locale) -> Result<(), String> {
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

const MEMORY_NODE_MAX_CHARS: usize = 320;

fn compact_node_fact(raw: &str) -> String {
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

const COPIED_EXCERPT_CHARS: usize = 80;
const COPIED_EXCERPT_STEP: usize = 20;
const PLAN_REFERENCE_TITLE_MAX_CHARS: usize = 120;
const UNKNOWN_CARD_PLACEHOLDER: &str = "<card>";

fn read_original_hint(artifact: &str) -> String {
    format!("get_artifact(id=\"{artifact}\")")
}

// Plano e artefato têm fonte própria: a memória guarda só o ponteiro, senão a cópia envelhece e gasta contexto.
pub(crate) fn copied_source_refusal(
    db: &Db,
    project_id: i64,
    fact: &str,
    card_id: Option<&str>,
) -> Option<String> {
    if contains_plan_ready(fact) || contains_plan_lot(fact) {
        let plan = artifact_id(
            card_id
                .map(str::trim)
                .filter(|id| !id.is_empty())
                .unwrap_or(UNKNOWN_CARD_PLACEHOLDER),
        );
        return Some(format!(
            "Memória rejeitada: o fato copia o conteúdo de um plano. Salve só a referência ({plan}, com o título) e uma frase curta orientando a ler o original com {}.",
            read_original_hint(&plan)
        ));
    }
    let document = copied_document(db, project_id, fact)?;
    Some(format!(
        "Memória rejeitada: o fato copia o conteúdo do artefato {} (\"{}\"). Salve só a referência (id e título) e uma frase curta orientando a ler o original com {}.",
        document.id,
        document.title,
        read_original_hint(&document.id)
    ))
}

fn normalized_for_copy(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

// Janelas sobrepostas: qualquer trecho copiado com mais de COPIED_EXCERPT_CHARS + STEP chars contém uma delas inteira.
fn copied_document(db: &Db, project_id: i64, fact: &str) -> Option<ArtifactDocument> {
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

pub(crate) fn save_memory_graph_fact(
    db: &Db,
    args: MemoryGraphSaveArgs,
) -> Result<ProjectMemory, String> {
    let compacted_fact = compact_node_fact(&args.fact);
    let fact = compacted_fact.as_str();
    if fact.is_empty() {
        return Err("O fato da memória não pode ser vazio.".to_string());
    }
    if let Some(refusal) = copied_source_refusal(db, args.project_id, &args.fact, args.card_id.as_deref()) {
        return Err(refusal);
    }
    if is_noise_memory_fact(fact) {
        return Err(
            "Memória rejeitada pelo Write Gate: informe uma decisão durável, regra ou mapa de arquivos (não erros transitórios)."
                .to_string(),
        );
    }
    validate_memory_relations(db, &args, i18n::locale_from_db(db))?;
    // Fail-closed: quando o projeto existe no disco e `files` foram informados, valida os caminhos.
    if !args.files.is_empty() {
        if let Ok(project) = db.project(args.project_id) {
            let root = std::path::Path::new(&project.path);
            if root.is_dir() {
                for f in &args.files {
                    let rel = f.trim();
                    if rel.is_empty() || rel.contains('*') {
                        continue;
                    }
                    let candidate = root.join(rel);
                    if !candidate.exists() {
                        return Err(format!(
                            "Contrato fail-closed: arquivo '{rel}' não existe no projeto."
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
            record_memory_evidence(db, args.project_id, &dup.id, &args.files, now_ms)?;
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
                .ok_or_else(|| "Memória reforçada não encontrada.".to_string());
        }
    }

    insert_memory_graph_fact(db, &args, fact, now_ms)
}

fn insert_memory_graph_fact(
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
    link_memory_graph_edges(db, args, &id, fact, pinned, now_ms)?;
    record_memory_evidence(db, args.project_id, &id, &args.files, now_ms)?;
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
        .ok_or_else(|| "Memória salva não encontrada.".to_string())
}

pub(crate) fn prepopulate_triage_graph_from_work_steps(
    db: &Db,
    project_id: i64,
    card_id: &str,
    _agent: &str,
    block: &str,
) {
    let now_ms = now_millis_i64();
    let card_node = format!("card:{card_id}");
    for line in block.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("files") || trimmed.starts_with("arquivos") {
            if let Some((_, rest)) = trimmed.split_once(':') {
                for token in rest.split(',') {
                    let path = token
                        .trim()
                        .trim_start_matches("read ")
                        .trim_start_matches("edit ")
                        .trim_start_matches("write ")
                        .trim();
                    if !path.is_empty() && (path.contains('/') || path.contains('\\') || path.contains('.')) {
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
    let previous = db
        .list_project_memories(project_id)
        .unwrap_or_default()
        .into_iter()
        .find(|m| m.is_active() && m.fact.contains(&hint));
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

const ESSENTIAL_PRIORITY: u8 = 0;
const COMPACTED_LINE_CHARS: usize = 96;
const COMPACTED_NOTE: &str = "[contexto compactado: %d linhas resumidas; memory_graph_query traz o conteúdo completo]";

struct ContextLine {
    priority: u8,
    text: String,
}

impl ContextLine {
    fn new(priority: u8, text: String) -> Self {
        Self { priority, text }
    }
}

fn context_chars(lines: &[ContextLine]) -> usize {
    lines.iter().map(|line| line.text.chars().count() + 1).sum()
}

// Estouro de orçamento nunca corta o fim: as linhas menos importantes encurtam primeiro, depois saem (com contagem), e o essencial fica.
fn fit_context_lines(mut lines: Vec<ContextLine>, max_chars: usize) -> String {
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
    let mut texts: Vec<String> = lines.into_iter().map(|line| line.text).collect();
    if compacted > 0 {
        let note = COMPACTED_NOTE.replace("%d", &compacted.to_string());
        texts.insert(texts.len().saturating_sub(1), note);
    }
    let joined = texts.join("\n");
    if joined.chars().count() <= max_chars {
        joined
    } else {
        let clipped: String = joined.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{clipped}…")
    }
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
            lines.push(ContextLine::new(0, format!("- [contexto triagem] {}", mem.fact.trim())));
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
            lines.push(ContextLine::new(1, format!("- [{palace}] {}", mem.fact.trim())));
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
    fit_context_lines(lines, max_chars)
}

pub(crate) fn memory_graph_query_exec(
    app: &AppHandle,
    args: MemoryGraphQueryArgs,
) -> Result<MemoryGraphQueryResult, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let detail = memory_graph_detail_of(db);
    let effective_limit = match detail.as_str() {
        "minimal" => args.limit.unwrap_or(6).min(6),
        "detailed" => args.limit.unwrap_or(28).max(20),
        _ => args.limit.unwrap_or(DEFAULT_QUERY_LIMIT),
    };
    let result = query_memory_graph(
        db,
        args.project_id,
        &args.query,
        effective_limit,
        args.intent,
    )?;
    let should_compact = match detail.as_str() {
        "minimal" => true,
        "detailed" => false,
        _ => args.compact,
    };
    if !should_compact {
        return Ok(result);
    }
    let focus = matching_node_ids(&result.nodes, &args.query);
    let (nodes, edges, compaction) = compact_graph(result.nodes, result.edges, &focus);
    Ok(MemoryGraphQueryResult {
        nodes,
        edges,
        compaction,
        ..result
    })
}

pub(crate) fn memory_graph_save_exec(
    app: &AppHandle,
    args: MemoryGraphSaveArgs,
) -> Result<ProjectMemory, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    save_memory_graph_fact(db, args)
}

#[tauri::command]
pub fn get_context_graph(
    app: AppHandle,
    args: GetContextGraphArgs,
) -> Result<ContextGraph, String> {
    get_context_graph_exec(&app, args)
}

#[tauri::command]
pub fn memory_graph_query(
    app: AppHandle,
    args: MemoryGraphQueryArgs,
) -> Result<MemoryGraphQueryResult, String> {
    memory_graph_query_exec(&app, args)
}

#[tauri::command]
pub fn memory_graph_save(
    app: AppHandle,
    args: MemoryGraphSaveArgs,
) -> Result<ProjectMemory, String> {
    let saved = memory_graph_save_exec(&app, args)?;
    emit_learning_changed(&app, saved.project_id);
    Ok(saved)
}

#[tauri::command]
pub async fn scan_project_graph(
    app: AppHandle,
    project_id: i64,
) -> Result<crate::orchestrator::repo_scan::ScanProjectGraphOutcome, String> {
    crate::orchestrator::repo_scan::scan_project_graph_for_project(&app, project_id).await
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;
    use crate::db::{
        work_steps_session_key, BacklogItem, MicroTask, NewArtifactDocument, NewProject,
        NewTurnWorkSteps, ScriptBlock,
    };

    static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

    struct TempDbDir(PathBuf);

    impl TempDbDir {
        fn new() -> Self {
            Self(std::env::temp_dir().join(format!(
                "vokia-context-graph-test-{}-{}",
                std::process::id(),
                NEXT_DIR.fetch_add(1, Ordering::SeqCst)
            )))
        }

        fn open(&self) -> Db {
            Db::open(&self.0).expect("temp db should open")
        }
    }

    impl Drop for TempDbDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn create_test_project(db: &Db, name: &str) -> i64 {
        db.insert_project(&NewProject {
            name,
            symbol: "folder",
            description: "",
            path: &format!("C:/tmp/{name}"),
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("project should be created")
        .id
    }

    fn make_active_card(id: &str, title: &str, who: &str, column: &str, files: Vec<&str>) -> BacklogItem {
        BacklogItem {
            id: id.to_string(),
            public_id: None,
            title: title.to_string(),
            kind: "task".to_string(),
            state: "vinculado".to_string(),
            stage: None,
            triage_step: None,
            parent: None,
            feature: None,
            tags: Vec::new(),
            description: None,
            plan: None,
            plan_note: None,
            user_request: None,
            children: None,
            who: who.to_string(),
            by: "voce".to_string(),
            is_new: None,
            column: Some(column.to_string()),
            priority: None,
            estimate: None,
            effort: None,
            execution_style: None,
            workspace_mode: None,
            questions: Vec::new(),
            micro: if files.is_empty() {
                Vec::new()
            } else {
                vec![MicroTask {
                    id: format!("{id}-m1"),
                    title: "Executar etapa".to_string(),
                    who: who.to_string(),
                    model: "sonnet".to_string(),
                    status: "em andamento".to_string(),
                    script: ScriptBlock {
                        context: "ctx".to_string(),
                        files: files.into_iter().map(str::to_string).collect(),
                        steps: vec!["step".to_string()],
                        done: vec!["done".to_string()],
                        limits: Vec::new(),
                    },
                    returned: None,
                    learned: None,
                }]
            },
            criteria: Vec::new(),
            activity: Vec::new(),
            links: Vec::new(),
            origin: "usuario".to_string(),
            branch: None,
            worktree_path: None,
            closed_by: None,
            closed_at: None,
            auto_attempts: 0,
            sprint_id: None,
            last_activity_at: None,
            interaction_count: 0,
            review_gate: false,
            error: None,
        }
    }

    #[test]
    fn empty_project_returns_empty_graph_gracefully() {
        let dir = TempDbDir::new();
        let db = dir.open();
        let project_id = create_test_project(&db, "empty-graph");

        let graph = build_context_graph(&db, project_id).expect("graph should build");
        assert_eq!(graph.project_id, project_id);
        assert!(graph.nodes.iter().all(|n| n.id == "keyword:vokia-tools" || n.id.starts_with("vokia-tool:")));
        for definition in crate::mcp::tools::definitions(crate::i18n::Locale::PtBr) {
            let id = format!("vokia-tool:{}", definition["name"].as_str().expect("nome da ferramenta"));
            assert!(graph.nodes.iter().any(|n| n.id == id), "{id} fora do grafo");
        }
        assert!(!graph.edges.is_empty());
        assert!(graph.optimizations.is_empty());
    }

    #[test]
    fn detects_conflict_when_two_cards_touch_same_file() {
        let dir = TempDbDir::new();
        let db = dir.open();
        let project_id = create_test_project(&db, "conflict-graph");

        let card_a = make_active_card("PIX-3", "Webhook Pix", "nina", "In progress", vec![]);
        let card_b = make_active_card("PAY-12", "Confirmar Pix", "leo", "In review", vec![]);
        db.save_backlog_item(project_id, &card_a).unwrap();
        db.save_backlog_item(project_id, &card_b).unwrap();

        let key_a = work_steps_session_key(project_id, "nina", Some("PIX-3"));
        db.insert_turn_work_steps(&NewTurnWorkSteps {
            project_id,
            agent: "nina",
            session_key: &key_a,
            card_id: Some("PIX-3"),
            provider: Some("claude"),
            block: "[work steps]\nfiles (ok): edit src/api/pix.ts\n[end work steps]",
            step_count: 1,
            omitted_count: 0,
            created_at: 1_000,
        })
        .unwrap();

        let key_b = work_steps_session_key(project_id, "leo", Some("PAY-12"));
        db.insert_turn_work_steps(&NewTurnWorkSteps {
            project_id,
            agent: "leo",
            session_key: &key_b,
            card_id: Some("PAY-12"),
            provider: Some("claude"),
            block: "[work steps]\nfiles (ok): edit src/api/pix.ts, create src/api/confirmacao.ts\n[end work steps]",
            step_count: 1,
            omitted_count: 0,
            created_at: 2_000,
        })
        .unwrap();

        let graph = build_context_graph(&db, project_id).expect("graph should build");

        let pix_node = graph
            .nodes
            .iter()
            .find(|n| n.kind == "file" && n.path.as_deref() == Some("src/api/pix.ts"))
            .expect("pix.ts node should exist");
        assert!(pix_node.conflict_risk);
        assert_eq!(pix_node.agents, vec!["leo", "nina"]);
        assert_eq!(pix_node.card_ids, vec!["PAY-12", "PIX-3"]);

        let conf_node = graph
            .nodes
            .iter()
            .find(|n| n.kind == "file" && n.path.as_deref() == Some("src/api/confirmacao.ts"))
            .expect("confirmacao.ts node should exist");
        assert!(!conf_node.conflict_risk);

        assert!(graph
            .edges
            .iter()
            .any(|e| e.kind == REL_CONFLICT_RISK && e.target == pix_node.id));
        assert!(graph
            .optimizations
            .iter()
            .any(|o| o.kind == "conflict" && o.files.contains(&"src/api/pix.ts".to_string())));
        assert!(graph.optimizations.iter().any(|o| o.kind == "order"));
    }

    #[test]
    fn builds_nodes_edges_and_artifact_links_for_active_cards() {
        let dir = TempDbDir::new();
        let db = dir.open();
        let project_id = create_test_project(&db, "full-graph");

        let active = make_active_card(
            "WEB-21",
            "Parcelas no checkout",
            "davi",
            "In progress",
            vec!["src/CheckoutPix.tsx", "src/parcelas.ts"],
        );
        let done_card = make_active_card(
            "WEB-10",
            "Antigo",
            "nina",
            "Done",
            vec!["src/legacy.ts"],
        );
        db.save_backlog_item(project_id, &active).unwrap();
        db.save_backlog_item(project_id, &done_card).unwrap();

        db.create_artifact_document(
            project_id,
            NewArtifactDocument {
                kind: "especificacao".to_string(),
                title: "Spec CheckoutPix.tsx".to_string(),
                summary: Some("Detalha o fluxo de parcelas".to_string()),
                body: None,
                file_path: None,
                tags: vec!["checkout".to_string()],
                author: Some("iara".to_string()),
                ..Default::default()
            },
        )
        .unwrap();

        let graph = build_context_graph(&db, project_id).expect("graph should build");

        assert!(graph.nodes.iter().any(|n| n.kind == "card" && n.label == "WEB-21"));
        assert!(!graph.nodes.iter().any(|n| n.kind == "card" && n.label == "WEB-10"));
        assert!(graph.nodes.iter().any(|n| n.kind == "artifact" && n.label == "Spec CheckoutPix.tsx"));
        assert!(graph.edges.iter().any(|e| e.kind == REL_TASK_PATH));
        assert!(graph.edges.iter().any(|e| e.kind == REL_ARTIFACT_LINK));
        assert!(graph.optimizations.iter().any(|o| o.kind == "context"));
        assert!(graph.optimizations.iter().any(|o| o.kind == "artifact"));
    }

    #[test]
    fn e2e_full_card_triage_plan_and_memory_graph_flow() {
        let dir = TempDbDir::new();
        let db = dir.open();
        let project_id = create_test_project(&db, "e2e-flow");

        // 1. Card criado em triagem com plano multi-etapa (2 micro-etapas)
        let mut card = make_active_card(
            "E2E-1",
            "Implementar autenticação com refresh token",
            "kairo",
            "Backlog",
            vec!["src/auth/token.rs", "src/auth/middleware.ts"],
        );
        let mut step2 = card.micro[0].clone();
        step2.id = "E2E-1-m2".to_string();
        step2.title = "Integrar middleware e testes".to_string();
        step2.status = "ready".to_string();
        card.micro.push(step2);
        db.save_backlog_item(project_id, &card).unwrap();

        // 2. Agente salva decisão arquitetural conectada a palavras-chave e card
        let saved = save_memory_graph_fact(
            &db,
            MemoryGraphSaveArgs {
                project_id,
                fact: "Usar rotação de refresh token com revogação em SQLite".to_string(),
                category: Some("decisao".to_string()),
                files: vec!["src/auth/token.rs".to_string()],
                card_id: Some("E2E-1".to_string()),
                author: Some("kairo".to_string()),
                wing: None,
                room: None,
                supersede_id: None,
                keywords: vec!["autenticacao".to_string(), "refresh".to_string()],
                relations: Vec::new(),
            },
        )
        .expect("memory_graph_save should succeed");
        assert_eq!(saved.source, "decisao");

        // 3. Aceita o plano e inicia desenvolvimento (In progress + atualização de etapa)
        card.column = Some("In progress".to_string());
        card.micro[0].status = "feito".to_string();
        card.micro[1].status = "em andamento".to_string();
        db.save_backlog_item(project_id, &card).unwrap();

        // 4. Outro agente consulta o grafo via palavra-chave (2-hop)
        let query_res = query_memory_graph(&db, project_id, "autenticacao", 10, QueryIntent::General)
            .expect("memory_graph_query should succeed");
        assert!(query_res.nodes.iter().any(|n| n.kind == "decision"));
        assert!(query_res.nodes.iter().any(|n| n.kind == "keyword" && n.label == "autenticacao"));
        assert!(query_res.compact_context.contains("[decisões]"));

        // 5. Contexto compacto injetado nas delegações contém decisões, palavras-chave e instruções
        let compact = build_compact_memory_context(&db, project_id, Some("E2E-1"), Some("kairo"), 2200);
        assert!(compact.contains("[núcleo]"));
        assert!(compact.contains("[palavras-chave]"));
        assert!(compact.contains("memory_graph_query"));
    }

    #[test]
    fn triage_work_steps_and_plan_prepopulate_card_graph_and_prioritize_context() {
        let dir = TempDbDir::new();
        let db = dir.open();
        let project_id = create_test_project(&db, "triage-graph");

        let mut card = make_active_card(
            "TRI-1",
            "Corrigir fila de notificacoes",
            "axiom",
            "Backlog",
            vec!["src/notify/queue.rs"],
        );
        card.priority = Some("alta".to_string());
        db.save_backlog_item(project_id, &card).unwrap();

        prepopulate_triage_graph_from_work_steps(
            &db,
            project_id,
            "TRI-1",
            "axiom",
            "[work steps]\nfiles (ok): read src/notify/worker.rs\n[end work steps]",
        );
        prepopulate_card_graph_from_plan(
            &db,
            project_id,
            "TRI-1",
            "axiom",
            &crate::db::ItemPlanInput {
                state: "proposto".to_string(),
                proposal: Some("Priorizar retry exponencial na fila".to_string()),
                plan: None,
                agent: Some("axiom".to_string()),
                public_id: Some("TRI-1".to_string()),
            },
        );

        let edges = db.list_memory_edges(project_id).unwrap();
        assert!(edges
            .iter()
            .any(|e| e.source_node == "card:TRI-1" && e.target_node == "file:src/notify/worker.rs"));

        let compact = build_compact_memory_context(&db, project_id, Some("TRI-1"), Some("kairo"), 2200);
        assert!(compact.contains("[prioridade da task] TRI-1 (alta)"));
        assert!(compact.contains("[contexto triagem]"));
    }
}
