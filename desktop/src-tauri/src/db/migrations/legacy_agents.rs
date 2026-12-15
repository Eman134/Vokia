use crate::agents::AGENT_ID_RENAMES;

// Ember orquestra e não ocupa time nem camada: o que sobrou dele nos dados sai, e o líder volta ao padrão.
pub(super) const ORCHESTRATOR_OUT_OF_TEAMS_SQL: &str = "
    DELETE FROM orch_flow_edges WHERE from_node = 'ember' OR to_node = 'ember';
    DELETE FROM orch_placements WHERE agent_id = 'ember';
    UPDATE orch_teams SET leader_agent = NULL WHERE leader_agent = 'ember';
    UPDATE orch_settings SET leader_agent = 'axiom' WHERE leader_agent = 'ember';
";

// Roda a cada abertura: só mexe em linhas que ainda guardam o id antigo, então repetir não muda nada.
pub(super) fn legacy_agent_sql() -> String {
    let renames: String = AGENT_ID_RENAMES
        .iter()
        .map(|(old, new)| rename_agent_sql(old, new))
        .collect();
    renames + ORCHESTRATOR_OUT_OF_TEAMS_SQL
}

pub(super) fn rename_agent_sql(old: &str, new: &str) -> String {
    format!(
        "
    UPDATE messages SET from_agent = '{new}' WHERE from_agent = '{old}';
    UPDATE messages SET to_agent = '{new}' WHERE to_agent = '{old}';
    UPDATE agent_pauses SET agent = '{new}' WHERE agent = '{old}';
    UPDATE agent_sessions SET agent = '{new}' WHERE agent = '{old}';
    UPDATE item_plans SET agent = '{new}' WHERE agent = '{old}';
    UPDATE orch_runs SET agent = '{new}' WHERE agent = '{old}';
    UPDATE orch_settings SET leader_agent = '{new}' WHERE leader_agent = '{old}';
    UPDATE orch_teams SET leader_agent = '{new}' WHERE leader_agent = '{old}';
    UPDATE orch_placements SET agent_id = '{new}' WHERE agent_id = '{old}';
    UPDATE orch_flow_edges SET from_node = '{new}' WHERE from_node = '{old}';
    UPDATE orch_flow_edges SET to_node = '{new}' WHERE to_node = '{old}';
    UPDATE queued_requests SET to_agent = '{new}' WHERE to_agent = '{old}';
    UPDATE flow_queue SET agent = '{new}' WHERE agent = '{old}';
    UPDATE orch_handoffs SET from_agent = '{new}' WHERE from_agent = '{old}';
    UPDATE orch_handoffs SET to_agent = '{new}' WHERE to_agent = '{old}';
    UPDATE backlog_items SET who = '{new}' WHERE who = '{old}';
    UPDATE backlog_items SET \"by\" = '{new}' WHERE \"by\" = '{old}';
    UPDATE backlog_items SET tasks = (
        SELECT json_group_array(json(CASE WHEN json_extract(value, '$.who') = '{old}' THEN json_set(value, '$.who', '{new}') ELSE value END)) FROM json_each(backlog_items.tasks)
    ) WHERE EXISTS (SELECT 1 FROM json_each(backlog_items.tasks) WHERE json_extract(value, '$.who') = '{old}');
    UPDATE channels SET members = (
        SELECT json_group_array(CASE WHEN value = '{old}' THEN '{new}' ELSE value END) FROM json_each(channels.members)
    ) WHERE EXISTS (SELECT 1 FROM json_each(channels.members) WHERE value = '{old}');
    UPDATE usage_records SET agent_id = '{new}' WHERE agent_id = '{old}';
    UPDATE turn_work_steps SET agent = '{new}' WHERE agent = '{old}';
"
    )
}
