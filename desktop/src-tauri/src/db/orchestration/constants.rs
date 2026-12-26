use crate::agents::Agent;

// Nó virtual "Você": só recebe pela regra escalar e nunca vira camada.
pub(super) const VOCE_NODE: &str = "voce";
pub(super) const INSTRUCTIONS_MAX_CHARS: usize = 4000;
pub(super) const MOVEMENTS_MIN_LIMIT: i64 = 1;

// Pontas do desenho de um flow: não são agentes, só o início e o fim da linha.
pub(crate) const FLOW_START: &str = "__inicio";
pub(crate) const FLOW_END: &str = "__fim";
pub(crate) const LINK_FLOW: &str = "fluxo";
pub(crate) const LINK_COMMUNICATION: &str = "comunicacao";
pub(crate) const GATEWAY_PARALLEL: &str = "paralelo";
pub(crate) const GATEWAY_EXCLUSIVE: &str = "exclusivo";
pub(super) const GATEWAY_ID_PREFIX: &str = "gw-";
pub(super) const ACTION_CONSULT: &str = "consultar";
pub(crate) const START_EDGE_EVENT: &str = "plano_aprovado";
pub(super) const START_EDGE_KIND: &str = "planejar";
// Mesmas medidas da grade da tela (CANVAS_AREA e posição inicial de cada camada); a migração repete os números em SQL.
pub(super) const FLOW_CANVAS_SIZE: f64 = 1600.0;
pub(super) const FLOW_GRID_ORIGIN_X: f64 = 300.0;
pub(super) const FLOW_GRID_ORIGIN_Y: f64 = 120.0;
// Passo da grade: cartão (168 x 76) mais folga para os conectores laterais e a linha entre eles.
pub(super) const FLOW_GRID_COLUMN_STEP: f64 = 268.0;
pub(super) const FLOW_GRID_ROW_STEP: f64 = 150.0;
// Último centro de cartão que ainda cabe na área: margem (32) mais meia largura do cartão (84).
pub(super) const FLOW_GRID_MAX_X: f64 = FLOW_CANVAS_SIZE - 32.0 - 84.0;

pub(crate) const DEFAULT_LEADER_AGENT: &str = "argo";

// Ember e Advisor ficam fora do mapa: não conduzem time nem ocupam posição de camada.
pub(super) fn is_orchestrator(agent_id: &str) -> bool {
    Agent::from_stored(agent_id).is_some_and(|agent| agent.is_outside_map())
}
pub(super) const DEFAULT_ENFORCEMENT: &str = "off";
pub(super) const DEFAULT_STEP_MODE: &str = "lotes";
pub(super) const DEFAULT_HUMAN_GATE: &str = "lote";
pub(super) const DEFAULT_WORKTREE_POLICY: &str = "paralelo";
pub(super) const DEFAULT_MAX_PARALLEL: i64 = 4;
pub(super) const DEFAULT_PAIR_TURN_LIMIT: i64 = 8;
pub(super) const DEFAULT_TASK_TURN_LIMIT: i64 = 60;

pub(super) const ENFORCEMENT_VALUES: &[&str] = &["off", "on"];
pub(super) const STEP_MODE_VALUES: &[&str] = &["lotes", "livre"];
pub(super) const HUMAN_GATE_VALUES: &[&str] = &["lote", "fim", "nunca"];
pub(super) const WORKTREE_POLICY_VALUES: &[&str] = &["sempre", "paralelo", "nunca"];
pub(super) const LAYER_KIND_VALUES: &[&str] = &["planejar", "implementar", "revisar", "pesquisar", "livre"];
pub(crate) const REQUEST_KIND_VALUES: &[&str] =
    &["planejar", "implementar", "testar", "revisar", "pesquisar"];
pub(crate) const WHEN_EVENT_VALUES: &[&str] = &[
    "plano_aprovado",
    "tarefa_concluida",
    "revisao_reprovou",
    "testes_falharam",
    "revisao_aprovou",
    "pedido_de_ajuda",
];
pub(super) const ACTION_DELEGATE: &str = "delegar";
pub(super) const ACTION_RETURN: &str = "devolver";
pub(super) const ACTION_ESCALATE: &str = "escalar";
pub(super) const LINK_VALUES: &[&str] = &[LINK_FLOW, LINK_COMMUNICATION];
pub(super) const SYNC_MODE_VALUES: &[&str] = &["sincrona", "assincrona"];
pub(super) const GATEWAY_KIND_VALUES: &[&str] = &[GATEWAY_PARALLEL, GATEWAY_EXCLUSIVE];
pub(super) const EDGE_ACTION_VALUES: &[&str] = &[
    ACTION_DELEGATE,
    ACTION_RETURN,
    ACTION_ESCALATE,
    ACTION_CONSULT,
];
pub(super) const FINAL_VALIDATION_VALUES: &[&str] = &["manual", "automatica"];

pub(super) struct Bounds {
    pub(super) field: &'static str,
    pub(super) min: i64,
    pub(super) max: i64,
}

pub(super) const MAX_PARALLEL: Bounds = Bounds {
    field: "max_parallel",
    min: 1,
    max: 8,
};
pub(super) const PAIR_TURN_LIMIT: Bounds = Bounds {
    field: "pair_turn_limit",
    min: 1,
    max: 50,
};
pub(super) const TASK_TURN_LIMIT: Bounds = Bounds {
    field: "task_turn_limit",
    min: 5,
    max: 200,
};

pub(super) const MAX_INSTANCES: Bounds = Bounds {
    field: "max_instances",
    min: 1,
    max: 4,
};
pub(super) const MAX_WORKTREES: Bounds = Bounds {
    field: "max_worktrees",
    min: 1,
    max: 8,
};
pub(super) const TURN_LIMIT: Bounds = Bounds {
    field: "turn_limit",
    min: 1,
    max: 50,
};
pub(super) const RETURN_COUNT: Bounds = Bounds {
    field: "return_count",
    min: 0,
    max: i64::MAX,
};
pub(super) const STAGE_STATE_VALUES: &[&str] = &["em_andamento", "aguardando", "escalada", "concluida"];
pub(super) const FLOW_MODE_VALUES: &[&str] = &["completo", "reduzido"];
