use rusqlite::{Connection, Transaction};

use super::backfills::{
    migrate_v48_drop_direct_chats, migrate_v49_scope_permission_results,
    migrate_v50_conversation_reads, migrate_v51_purge_deleted_channels,
    migrate_v52_performance_indexes,
};
use super::flow_wording::migrate_v54_flow_wording;
use super::artifact_search::migrate_v56_artifact_search_tabs;
use super::link_artifacts::migrate_v55_link_artifacts;
use super::task_card_updates::migrate_v57_task_card_updates;
use super::memory_hygiene::{migrate_v53_memory_graph_and_message_scope_hygiene, migrate_v58_memory_edges_by_target};
use super::project_scope_and_ephemeral::{
    migrate_v44_project_scoped_agents_flows, migrate_v45_ephemeral_work,
    migrate_v46_ephemeral_provider_and_saved, migrate_v59_ephemeral_reasoning_effort,
    migrate_v60_ephemeral_runs, migrate_v61_ephemeral_progress,
};
use super::versions::{migrate_v20_consolidate_post_baseline, migrate_v21_message_pagination_indexes, migrate_v22_orch_events, migrate_v23_pty_workspace, migrate_v24_backlog_execution_style, migrate_v25_artifact_groups, migrate_v26_backlog_workspace_mode, migrate_v27_channel_instructions, migrate_v28_channel_team_and_archive, migrate_v29_artifact_archived_at, migrate_v30_decision_questions, migrate_v31_project_worktree_and_gate, migrate_v32_criterion_blocked, migrate_v33_quick_runs_and_card_budget, migrate_v34_artifact_tabs_and_versions, migrate_v35_prototype_artifact_kind, migrate_v36_inbox_acks, migrate_v37_project_card_settings, migrate_v38_agent_card_sessions, migrate_v39_memory_category, migrate_v40_context_usage, migrate_v41_artifact_version_turns, migrate_v42_unlimited_prototype_body, migrate_v43_reconcile_done_plan_stages, migrate_v44_memory_evidence};

pub(super) const SCHEMA: &str = include_str!("../schema.sql");

// Versão gravada em schema_version para um banco novo criado a partir de schema.sql.
pub(super) const BASELINE_VERSION: i64 = 19;

pub(super) type MigrationFn = fn(&Transaction) -> rusqlite::Result<()>;

pub(super) const MIGRATIONS: &[(i64, MigrationFn)] = &[
    (20, migrate_v20_consolidate_post_baseline),
    (21, migrate_v21_message_pagination_indexes),
    (22, migrate_v22_orch_events),
    (23, migrate_v23_pty_workspace),
    (24, migrate_v24_backlog_execution_style),
    (25, migrate_v25_artifact_groups),
    (26, migrate_v26_backlog_workspace_mode),
    (27, migrate_v27_channel_instructions),
    (28, migrate_v28_channel_team_and_archive),
    (29, migrate_v29_artifact_archived_at),
    (30, migrate_v30_decision_questions),
    (31, migrate_v31_project_worktree_and_gate),
    (32, migrate_v32_criterion_blocked),
    (33, migrate_v33_quick_runs_and_card_budget),
    (34, migrate_v34_artifact_tabs_and_versions),
    (35, migrate_v35_prototype_artifact_kind),
    (36, migrate_v36_inbox_acks),
    (37, migrate_v37_project_card_settings),
    (38, migrate_v38_agent_card_sessions),
    (39, migrate_v39_memory_category),
    (40, migrate_v40_context_usage),
    (41, migrate_v41_artifact_version_turns),
    (42, migrate_v42_unlimited_prototype_body),
    (43, migrate_v43_reconcile_done_plan_stages),
    (44, migrate_v44_memory_evidence),
    (45, migrate_v44_project_scoped_agents_flows),
    (46, migrate_v45_ephemeral_work),
    (47, migrate_v46_ephemeral_provider_and_saved),
    (48, migrate_v48_drop_direct_chats),
    (49, migrate_v49_scope_permission_results),
    (50, migrate_v50_conversation_reads),
    (51, migrate_v51_purge_deleted_channels),
    (52, migrate_v52_performance_indexes),
    (53, migrate_v53_memory_graph_and_message_scope_hygiene),
    (54, migrate_v54_flow_wording),
    (55, migrate_v55_link_artifacts),
    (56, migrate_v56_artifact_search_tabs),
    (57, migrate_v57_task_card_updates),
    (58, migrate_v58_memory_edges_by_target),
    (59, migrate_v59_ephemeral_reasoning_effort),
    (60, migrate_v60_ephemeral_runs),
    (61, migrate_v61_ephemeral_progress),
];

pub(in crate::db) fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL)")?;
    let mut current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
        [],
        |row| row.get(0),
    )?;
    if current == 0 {
        let tx = conn.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.execute(
            "INSERT INTO schema_version(version) VALUES (?1)",
            [BASELINE_VERSION],
        )?;
        tx.commit()?;
        current = BASELINE_VERSION;
    } else if current < BASELINE_VERSION {
        return Err(rusqlite::Error::InvalidParameterName(format!(
            "banco na versão {current}; a versão mínima suportada é {BASELINE_VERSION}"
        )));
    }
    for &(version, step) in MIGRATIONS {
        if current < version {
            let tx = conn.transaction()?;
            step(&tx)?;
            tx.execute("INSERT INTO schema_version(version) VALUES (?1)", [version])?;
            tx.commit()?;
            current = version;
        }
    }
    Ok(())
}
