use serde::{Deserialize, Serialize};

use super::constants::FLOW_START;
use super::model::{OrchestrationSettings, Placement};

const NEW_PLACEMENT_INSTANCES: i64 = 1;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LayerDraft {
    pub id: Option<String>,
    pub name: String,
    pub description: String,
    pub kind: String,
    pub instructions: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamDraft {
    pub id: Option<String>,
    pub name: String,
    pub instructions: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacementDraft {
    pub agent_id: String,
    pub team_id: String,
    pub layer_id: String,
    pub instructions: String,
    pub max_instances: i64,
    pub pos_x: Option<f64>,
    pub pos_y: Option<f64>,
    #[serde(default)]
    pub criteria: String,
    pub max_worktrees: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowNodeDraft {
    pub agent_id: String,
    pub layer_id: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowGatewayDraft {
    pub id: String,
    pub kind: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowEdgeDraft {
    pub from_node: String,
    pub to_node: String,
    pub link: String,
    pub sync_mode: String,
    pub when_event: String,
    #[serde(default)]
    pub is_default: bool,
    pub action: String,
    pub kind: String,
    pub turn_limit: Option<i64>,
    #[serde(default)]
    pub curve: f64,
    #[serde(default)]
    pub instructions: String,
}

#[derive(Clone, Debug, Deserialize)]
pub struct FlowPoint {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TeamFlowDraft {
    pub nodes: Vec<FlowNodeDraft>,
    pub gateways: Vec<FlowGatewayDraft>,
    pub edges: Vec<FlowEdgeDraft>,
    pub start: Option<FlowPoint>,
    pub end: Option<FlowPoint>,
}

#[derive(Clone, Debug, Serialize)]
pub struct FlowProblem {
    pub code: &'static str,
    pub node: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HandoffDraft {
    pub run_id: Option<i64>,
    pub from_agent: String,
    pub to_agent: String,
    pub from_layer: Option<String>,
    pub to_layer: Option<String>,
    pub action: String,
    pub kind: String,
    pub item_id: Option<String>,
    pub return_count: i64,
    pub message_id: Option<i64>,
    pub event: Option<String>,
    pub edge_id: Option<i64>,
}

#[derive(Clone, Debug)]
pub struct OrchestrationSeed {
    pub settings: OrchestrationSettings,
    pub layers: Vec<LayerDraft>,
    pub team: TeamDraft,
    pub leader_agent: Option<String>,
    pub start: Option<FlowPoint>,
    pub end: Option<FlowPoint>,
    pub placements: Vec<PlacementDraft>,
    pub gateways: Vec<FlowGatewayDraft>,
    pub edges: Vec<FlowEdgeDraft>,
}

impl PlacementDraft {
    // Reposicionar pelo fluxo mantém o que o agente já tinha gravado; quem entra agora começa com uma instância.
    pub(super) fn for_flow_node(node: &FlowNodeDraft, team_id: &str, kept: Option<Placement>) -> Self {
        let (instructions, max_instances, criteria, max_worktrees) = match kept {
            Some(placement) => (
                placement.instructions,
                placement.max_instances,
                placement.criteria,
                placement.max_worktrees,
            ),
            None => (String::new(), NEW_PLACEMENT_INSTANCES, String::new(), None),
        };
        Self {
            agent_id: node.agent_id.clone(),
            team_id: team_id.to_string(),
            layer_id: node.layer_id.clone(),
            instructions,
            max_instances,
            pos_x: Some(node.pos_x),
            pos_y: Some(node.pos_y),
            criteria,
            max_worktrees,
        }
    }
}

impl TeamFlowDraft {
    pub(super) fn has_node(&self, agent_id: &str) -> bool {
        self.nodes.iter().any(|node| node.agent_id == agent_id)
    }

    // O líder é o destino da seta de início, desde que seja um nó do próprio fluxo.
    pub(super) fn leader(&self) -> Option<&str> {
        self.edges
            .iter()
            .find(|edge| edge.from_node == FLOW_START)
            .map(|edge| edge.to_node.as_str())
            .filter(|node| self.has_node(node))
    }
}
