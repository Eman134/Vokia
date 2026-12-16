use rusqlite::Row;

use super::model::{FlowEdge, FlowGateway, Handoff, Layer, OrchestrationSettings, Placement, TaskStage, Team};

pub(super) fn settings_from_row(row: &Row<'_>) -> rusqlite::Result<OrchestrationSettings> {
    Ok(OrchestrationSettings {
        enforcement: row.get(0)?,
        leader_agent: row.get(1)?,
        step_mode: row.get(2)?,
        human_gate: row.get(3)?,
        max_parallel: row.get(4)?,
        pair_turn_limit: row.get(5)?,
        task_turn_limit: row.get(6)?,
        worktree_policy: row.get(7)?,
    })
}

pub(super) fn layer_from_row(row: &Row<'_>) -> rusqlite::Result<Layer> {
    Ok(Layer {
        id: row.get(0)?,
        name: row.get(1)?,
        description: row.get(2)?,
        position: row.get(3)?,
        kind: row.get(4)?,
        instructions: row.get(5)?,
    })
}

pub(super) fn team_from_row(row: &Row<'_>) -> rusqlite::Result<Team> {
    Ok(Team {
        id: row.get(0)?,
        name: row.get(1)?,
        position: row.get(2)?,
        leader_agent: row.get(3)?,
        instructions: row.get(4)?,
        final_validation: row.get(5)?,
        start_x: row.get(6)?,
        start_y: row.get(7)?,
        end_x: row.get(8)?,
        end_y: row.get(9)?,
        judge_full_flow: row.get::<_, i64>(10)? == 1,
    })
}

pub(super) fn stage_from_row(row: &Row<'_>) -> rusqlite::Result<TaskStage> {
    Ok(TaskStage {
        project_id: row.get(0)?,
        item_id: row.get(1)?,
        agent: row.get(2)?,
        layer_id: row.get(3)?,
        edge_id: row.get(4)?,
        flow_mode: row.get(5)?,
        state: row.get(6)?,
        retries: row.get(7)?,
        updated_at: row.get(8)?,
    })
}

pub(super) fn gateway_from_row(row: &Row<'_>) -> rusqlite::Result<FlowGateway> {
    Ok(FlowGateway {
        id: row.get(0)?,
        team_id: row.get(1)?,
        kind: row.get(2)?,
        pos_x: row.get(3)?,
        pos_y: row.get(4)?,
    })
}

pub(super) fn placement_from_row(row: &Row<'_>) -> rusqlite::Result<Placement> {
    Ok(Placement {
        agent_id: row.get(0)?,
        team_id: row.get(1)?,
        layer_id: row.get(2)?,
        instructions: row.get(3)?,
        max_instances: row.get(4)?,
        pos_x: row.get(5)?,
        pos_y: row.get(6)?,
        criteria: row.get(7)?,
        max_worktrees: row.get(8)?,
    })
}

pub(super) fn edge_from_row(row: &Row<'_>) -> rusqlite::Result<FlowEdge> {
    Ok(FlowEdge {
        id: row.get(0)?,
        team_id: row.get(1)?,
        from_node: row.get(2)?,
        to_node: row.get(3)?,
        link: row.get(4)?,
        sync_mode: row.get(5)?,
        when_event: row.get(6)?,
        is_default: row.get(7)?,
        action: row.get(8)?,
        kind: row.get(9)?,
        turn_limit: row.get(10)?,
        curve: row.get(11)?,
        position: row.get(12)?,
        instructions: row.get(13)?,
    })
}

pub(super) fn handoff_from_row(row: &Row<'_>) -> rusqlite::Result<Handoff> {
    Ok(Handoff {
        id: row.get(0)?,
        run_id: row.get(1)?,
        from_agent: row.get(2)?,
        to_agent: row.get(3)?,
        from_layer: row.get(4)?,
        to_layer: row.get(5)?,
        action: row.get(6)?,
        kind: row.get(7)?,
        item_id: row.get(8)?,
        return_count: row.get(9)?,
        message_id: row.get(10)?,
        created_at: row.get(11)?,
        event: row.get(12)?,
        edge_id: row.get(13)?,
    })
}
