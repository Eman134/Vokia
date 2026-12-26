
pub(in crate::db) const INSERT_EDGE_SQL: &str =
    "INSERT INTO orch_flow_edges (project_id, team_id, from_node, to_node, link, \
    sync_mode, when_event, is_default, action, kind, turn_limit, curve, instructions, position) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, \
        (SELECT COALESCE(MAX(position) + 1, 0) FROM orch_flow_edges WHERE project_id = ?1 AND team_id = ?2))";

pub(super) const SETTINGS_COLUMNS: &str = "enforcement, leader_agent, step_mode, human_gate, max_parallel, \
    pair_turn_limit, task_turn_limit, worktree_policy";
pub(super) const LAYER_COLUMNS: &str = "id, name, description, position, kind, instructions";
pub(super) const TEAM_COLUMNS: &str = "id, name, position, leader_agent, instructions, final_validation, \
    start_x, start_y, end_x, end_y, judge_full_flow";
pub(super) const STAGE_COLUMNS: &str =
    "project_id, item_id, agent, layer_id, edge_id, flow_mode, state, retries, updated_at";
pub(super) const NOW_MS_SQL: &str = "CAST(unixepoch('subsec') * 1000 AS INTEGER)";
// Um movimento novo (passagem) põe a etapa em andamento e zera as tentativas de reenvio. `flow_mode` sobrevive,
// exceto quando a task anterior já tinha concluído: aí é um ciclo novo e o julgamento recomeça.
pub(super) const STAGE_UPSERT_SQL: &str = "INSERT INTO orch_task_stages (project_id, item_id, agent, layer_id, edge_id, state, retries, updated_at) \
    VALUES (?1, ?2, ?3, ?4, ?5, 'em_andamento', 0, CAST(unixepoch('subsec') * 1000 AS INTEGER)) \
    ON CONFLICT (project_id, item_id) DO UPDATE SET agent = excluded.agent, layer_id = excluded.layer_id, \
        edge_id = excluded.edge_id, \
        flow_mode = CASE WHEN orch_task_stages.state = 'concluida' THEN NULL ELSE orch_task_stages.flow_mode END, \
        state = 'em_andamento', retries = 0, updated_at = excluded.updated_at";
pub(super) const GATEWAY_COLUMNS: &str = "id, team_id, kind, pos_x, pos_y";
pub(super) const PLACEMENT_COLUMNS: &str = "agent_id, team_id, layer_id, instructions, max_instances, \
    pos_x, pos_y, criteria, max_worktrees";
pub(super) const EDGE_COLUMNS: &str =
    "id, team_id, from_node, to_node, link, sync_mode, when_event, is_default, \
    action, kind, turn_limit, curve, position, instructions";
pub(super) const HANDOFF_COLUMNS: &str = "id, run_id, from_agent, to_agent, from_layer, to_layer, action, \
    kind, item_id, return_count, message_id, created_at, event, edge_id";
