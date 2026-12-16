use serde::{Deserialize, Serialize};

use super::constants::{DEFAULT_ENFORCEMENT, DEFAULT_HUMAN_GATE, DEFAULT_LEADER_AGENT, DEFAULT_MAX_PARALLEL, DEFAULT_PAIR_TURN_LIMIT, DEFAULT_STEP_MODE, DEFAULT_TASK_TURN_LIMIT, DEFAULT_WORKTREE_POLICY};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationSettings {
    pub enforcement: String,
    pub leader_agent: String,
    pub step_mode: String,
    pub human_gate: String,
    pub max_parallel: i64,
    pub pair_turn_limit: i64,
    pub task_turn_limit: i64,
    pub worktree_policy: String,
}

impl Default for OrchestrationSettings {
    fn default() -> Self {
        Self {
            enforcement: DEFAULT_ENFORCEMENT.to_string(),
            leader_agent: DEFAULT_LEADER_AGENT.to_string(),
            step_mode: DEFAULT_STEP_MODE.to_string(),
            human_gate: DEFAULT_HUMAN_GATE.to_string(),
            max_parallel: DEFAULT_MAX_PARALLEL,
            pair_turn_limit: DEFAULT_PAIR_TURN_LIMIT,
            task_turn_limit: DEFAULT_TASK_TURN_LIMIT,
            worktree_policy: DEFAULT_WORKTREE_POLICY.to_string(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingOutcome {
    pub class: String,
    pub tier: String,
    pub cards: i64,
    pub returned: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Layer {
    pub id: String,
    pub name: String,
    pub description: String,
    pub position: i64,
    pub kind: String,
    pub instructions: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Team {
    pub id: String,
    pub name: String,
    pub position: i64,
    pub leader_agent: Option<String>,
    pub instructions: String,
    pub final_validation: String,
    pub start_x: Option<f64>,
    pub start_y: Option<f64>,
    pub end_x: Option<f64>,
    pub end_y: Option<f64>,
    // Opção do líder: quando ligada, ele julga pela complexidade se a task usa o fluxo completo ou reduzido.
    pub judge_full_flow: bool,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    pub agent_id: String,
    pub team_id: String,
    pub layer_id: String,
    pub instructions: String,
    pub max_instances: i64,
    pub pos_x: f64,
    pub pos_y: f64,
    pub criteria: String,
    pub max_worktrees: Option<i64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowEdge {
    pub id: i64,
    pub team_id: String,
    pub from_node: String,
    pub to_node: String,
    pub link: String,
    pub sync_mode: String,
    pub when_event: String,
    pub is_default: bool,
    pub action: String,
    pub kind: String,
    pub turn_limit: Option<i64>,
    pub curve: f64,
    // Instrução da ligação (como o agente chega até aqui); vai no prompt de quem envia por ela.
    pub instructions: String,
    pub position: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowGateway {
    pub id: String,
    pub team_id: String,
    pub kind: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Handoff {
    pub id: i64,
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
    pub created_at: i64,
    pub event: Option<String>,
    pub edge_id: Option<i64>,
}

// Etapa atual de uma task com card: o agente (nó) e a camada que o segura agora.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskStage {
    pub project_id: i64,
    pub item_id: String,
    pub agent: String,
    pub layer_id: Option<String>,
    pub edge_id: Option<i64>,
    pub flow_mode: Option<String>,
    pub state: String,
    pub retries: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrchestrationSnapshot {
    pub settings: OrchestrationSettings,
    pub layers: Vec<Layer>,
    pub teams: Vec<Team>,
    pub placements: Vec<Placement>,
    pub edges: Vec<FlowEdge>,
    pub gateways: Vec<FlowGateway>,
    // Etapas de todas as tasks com card; quem usa filtra pelo projeto.
    pub task_stages: Vec<TaskStage>,
}
