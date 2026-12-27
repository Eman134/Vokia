use serde::{Deserialize, Serialize};

use super::category::MemoryCategory;
use super::usage::ContextUsage;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryOriginType {
    Manual,
    Pinned,
    Review,
    Auto,
}

impl MemoryOriginType {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Pinned => "pinned",
            Self::Review => "review",
            Self::Auto => "auto",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "manual" => Self::Manual,
            "pinned" => Self::Pinned,
            "auto" => Self::Auto,
            _ => Self::Review,
        }
    }

    pub fn is_protected(self) -> bool {
        matches!(self, Self::Manual | Self::Pinned)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectMemory {
    pub id: String,
    pub project_id: i64,
    pub fact: String,
    pub source: String,
    pub origin_type: MemoryOriginType,
    pub pinned: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_from: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub valid_until: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub superseded_by: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wing: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub room: Option<String>,
    pub category: MemoryCategory,
    #[serde(default)]
    pub usage: ContextUsage,
    pub created_at: i64,
    pub updated_at: i64,
}

impl ProjectMemory {
    pub fn is_protected(&self) -> bool {
        self.pinned || self.origin_type.is_protected()
    }

    pub fn is_active(&self) -> bool {
        self.valid_until.is_none() && self.superseded_by.is_none()
    }
}

#[derive(Clone, Debug)]
pub struct NewProjectMemory<'a> {
    pub id: &'a str,
    pub project_id: i64,
    pub fact: &'a str,
    pub source: &'a str,
    pub origin_type: MemoryOriginType,
    pub pinned: bool,
    pub author: Option<&'a str>,
    pub category: Option<MemoryCategory>,
    pub now_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SuggestionKind {
    Memory,
    Skill,
}

impl SuggestionKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Memory => "memory",
            Self::Skill => "skill",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "memory" => Some(Self::Memory),
            "skill" => Some(Self::Skill),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SuggestionOperation {
    Add,
    Update,
    Forget,
    Create,
}

impl SuggestionOperation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Update => "update",
            Self::Forget => "forget",
            Self::Create => "create",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "add" => Some(Self::Add),
            "update" => Some(Self::Update),
            "forget" => Some(Self::Forget),
            "create" => Some(Self::Create),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SuggestionStatus {
    Pending,
    Applied,
    Dismissed,
}

impl SuggestionStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Applied => "applied",
            Self::Dismissed => "dismissed",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "pending" => Some(Self::Pending),
            "applied" => Some(Self::Applied),
            "dismissed" => Some(Self::Dismissed),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SkillScope {
    #[default]
    Project,
    Global,
}

impl SkillScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Project => "project",
            Self::Global => "global",
        }
    }

    pub fn parse(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "global" => Self::Global,
            _ => Self::Project,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningSuggestion {
    pub id: String,
    pub project_id: i64,
    pub kind: SuggestionKind,
    pub operation: SuggestionOperation,
    pub status: SuggestionStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target_memory_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub skill_slug: Option<String>,
    pub skill_scope: SkillScope,
    pub title: String,
    pub content: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub previous_content: Option<String>,
    pub rationale: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category: Option<MemoryCategory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_card_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resolved_at: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct NewLearningSuggestion<'a> {
    pub id: &'a str,
    pub project_id: i64,
    pub kind: SuggestionKind,
    pub operation: SuggestionOperation,
    pub status: SuggestionStatus,
    pub target_memory_id: Option<&'a str>,
    pub skill_slug: Option<&'a str>,
    pub skill_scope: SkillScope,
    pub title: &'a str,
    pub content: &'a str,
    pub previous_content: Option<&'a str>,
    pub rationale: &'a str,
    pub category: Option<MemoryCategory>,
    pub source_agent: Option<&'a str>,
    pub source_card_id: Option<&'a str>,
    pub provider_id: Option<&'a str>,
    pub model: Option<&'a str>,
    pub now_ms: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LearningReviewState {
    pub project_id: i64,
    pub last_reviewed_message_id: i64,
    pub turns_since_review: u32,
    pub last_turn_at: i64,
    pub last_review_at: i64,
    pub last_reviewed_step_id: i64,
    pub failed_attempts: u32,
    pub retry_after: i64,
}

#[derive(Clone, Debug)]
pub struct ReviewMessageEntry {
    pub id: i64,
    pub from_agent: String,
    pub to_agent: String,
    pub text: String,
    pub item_id: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryEdge {
    pub source_node: String,
    pub target_node: String,
    pub relation: String,
    pub weight: i64,
    pub confidence: f64,
}

impl MemoryEdge {
    pub fn strength(&self) -> f64 {
        self.weight as f64 * self.confidence
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryEvidence {
    pub memory_id: String,
    pub path: String,
    pub content_hash: String,
}
