use serde::{Deserialize, Serialize};

use crate::db::ProjectMemory;

use super::super::graph_compact::GraphCompaction;
use super::super::memory_evidence::MemoryEvidenceReport;

pub(super) const REL_TOUCHES_FILE: &str = "touches_file";
pub(super) const REL_ABOUT_CARD: &str = "about_card";
pub(super) const REL_HAS_KEYWORD: &str = "has_keyword";
pub(super) const REL_TASK_PATH: &str = "task_path";
pub(super) const REL_CONFLICT_RISK: &str = "conflict_risk";
pub(super) const REL_ARTIFACT_LINK: &str = "artifact_link";
pub(super) const REL_SUPERSEDED_BY: &str = "superseded_by";
pub(super) const REL_DEPENDS_ON: &str = "depends_on";
pub(super) const REL_PART_OF: &str = "part_of";
pub(super) const REL_CONTRADICTS: &str = "contradicts";
pub(super) const REL_DECIDED_FOR: &str = "decided_for";

// Confiança à moda de claims: inferido por heurística < afirmado pelo agente < fato fixado (macro/arquitetura).
pub(super) const CONFIDENCE_INFERRED: f64 = 0.5;
pub(super) const CONFIDENCE_ASSERTED: f64 = 0.7;
pub(super) const CONFIDENCE_PINNED: f64 = 0.85;

pub(super) const NODE_PREFIXES: [&str; 4] = ["memory:", "file:", "card:", "keyword:"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MemoryRelationKind {
    DependsOn,
    PartOf,
    Contradicts,
    DecidedFor,
}

impl MemoryRelationKind {
    pub(super) fn as_str(self) -> &'static str {
        match self {
            Self::DependsOn => REL_DEPENDS_ON,
            Self::PartOf => REL_PART_OF,
            Self::Contradicts => REL_CONTRADICTS,
            Self::DecidedFor => REL_DECIDED_FOR,
        }
    }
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
    pub(super) fn admits(self, relation: &str) -> bool {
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

pub(super) type EdgeKey = (String, String, String);
