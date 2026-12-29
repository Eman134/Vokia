use serde::{Deserialize, Serialize};

use crate::db::project_roles::role_slug;
use crate::orchestrator::fallback::LlmTarget;
use crate::providers::ModelTier;

use super::agent_import::portable_agent_id;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableRole {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub instructions: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableAgent {
    #[serde(default)]
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub role_slug: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub chat_color: Option<String>,
    #[serde(default)]
    pub cli: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub model_tier: Option<ModelTier>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default = "default_true")]
    pub follow_default_llm: bool,
    #[serde(default)]
    pub fallback: Vec<LlmTarget>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub economy_model: Option<LlmTarget>,
    #[serde(default)]
    pub extra_instructions: String,
    #[serde(default)]
    pub extra_dirs: Vec<String>,
    #[serde(default)]
    pub notification_mode: Option<String>,
    #[serde(default)]
    pub backup_mode: Option<String>,
    #[serde(default)]
    pub embedded_role: Option<PortableRole>,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableLayer {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub position: i64,
    pub kind: String,
    #[serde(default)]
    pub instructions: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortablePlacement {
    pub agent_slug: String,
    pub layer_slug: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default = "default_one")]
    pub max_instances: i64,
    #[serde(default)]
    pub pos_x: f64,
    #[serde(default)]
    pub pos_y: f64,
    #[serde(default)]
    pub criteria: String,
    #[serde(default)]
    pub max_worktrees: Option<i64>,
}

fn default_one() -> i64 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableGateway {
    pub key: String,
    pub kind: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableEdge {
    pub from_node: String,
    pub to_node: String,
    #[serde(default = "default_link")]
    pub link: String,
    #[serde(default = "default_sync")]
    pub sync_mode: String,
    pub when_event: String,
    #[serde(default)]
    pub is_default: bool,
    pub action: String,
    pub kind: String,
    #[serde(default)]
    pub turn_limit: Option<i64>,
    #[serde(default)]
    pub curve: f64,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub position: i64,
}

fn default_link() -> String {
    "fluxo".to_string()
}

fn default_sync() -> String {
    "sincrona".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableFlow {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub leader_agent_slug: Option<String>,
    #[serde(default)]
    pub instructions: String,
    #[serde(default = "default_manual")]
    pub final_validation: String,
    #[serde(default)]
    pub start_x: Option<f64>,
    #[serde(default)]
    pub start_y: Option<f64>,
    #[serde(default)]
    pub end_x: Option<f64>,
    #[serde(default)]
    pub end_y: Option<f64>,
    #[serde(default)]
    pub judge_full_flow: bool,
    #[serde(default)]
    pub layers: Vec<PortableLayer>,
    #[serde(default)]
    pub placements: Vec<PortablePlacement>,
    #[serde(default)]
    pub gateways: Vec<PortableGateway>,
    #[serde(default)]
    pub edges: Vec<PortableEdge>,
    #[serde(default)]
    pub agents: Vec<PortableAgent>,
    #[serde(default)]
    pub roles: Vec<PortableRole>,
}

fn default_manual() -> String {
    "manual".to_string()
}

// O id que o item terá no projeto. A prévia e a importação usam a mesma regra, senão um conflito passaria despercebido.
impl PortableRole {
    pub fn id(&self) -> String {
        slug_or_name(&self.slug, &self.name)
    }
}

impl PortableAgent {
    pub fn id(&self) -> String {
        portable_agent_id(&self.slug, &self.name)
    }
}

impl PortableFlow {
    pub fn id(&self) -> String {
        slug_or_name(&self.slug, &self.name)
    }
}

fn slug_or_name(slug: &str, name: &str) -> String {
    if slug.is_empty() {
        role_slug(name)
    } else {
        slug.to_string()
    }
}
