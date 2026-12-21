use rusqlite::Transaction;

use super::backfills::{backfill_agent_message_channels, backfill_done_closed_at};
use super::columns::{HAS_COLUMN, ensure_column, ensure_columns};
use super::flow_migration::migrate_flow;
use super::global_orchestration::make_orchestration_global;
use super::learning_schema::{LEARNING_SCHEMA, MEMORY_EVIDENCE_SCHEMA};
use super::legacy_agents::legacy_agent_sql;
use super::plan_artifacts::{migrate_artifact_documents, migrate_micro_tasks, migrate_plan_artifacts};
use super::search_fts::migrate_search_fts;
use super::table_schemas::{AGENT_CARD_SESSIONS_SCHEMA, ARTIFACTS_SCHEMA, ARTIFACT_DOCUMENTS_SCHEMA, ATTACHMENTS_SCHEMA, DECISIONS_SCHEMA, INBOX_ACKS_SCHEMA, PERMISSION_SCHEMA, PROJECT_CARD_SETTINGS_SCHEMA, QUEUED_REQUESTS_SCHEMA, RUNS_SCHEMA, SPRINTS_SCHEMA, TASK_EXECUTIONS_SCHEMA, TURN_WORK_STEPS_SCHEMA, USAGE_RECORDS_SCHEMA};

// Tabelas e colunas que bancos anteriores à v20 criavam a cada abertura, agora reunidas numa migração.
const POST_BASELINE_TABLES: &[&str] = &[
    RUNS_SCHEMA,
    PERMISSION_SCHEMA,
    ARTIFACTS_SCHEMA,
    ARTIFACT_DOCUMENTS_SCHEMA,
    ATTACHMENTS_SCHEMA,
    QUEUED_REQUESTS_SCHEMA,
    USAGE_RECORDS_SCHEMA,
    TURN_WORK_STEPS_SCHEMA,
    LEARNING_SCHEMA,
    SPRINTS_SCHEMA,
    TASK_EXECUTIONS_SCHEMA,
    DECISIONS_SCHEMA,
];

const POST_BASELINE_COLUMNS: &[(&str, &str, &str)] = &[
    ("backlog_items", "review_gate", "INTEGER NOT NULL DEFAULT 0"),
    ("backlog_items", "sprint_id", "TEXT"),
    ("project_memories", "valid_from", "INTEGER"),
    ("project_memories", "valid_until", "INTEGER"),
    ("project_memories", "superseded_by", "TEXT"),
    ("project_memories", "wing", "TEXT"),
    ("project_memories", "room", "TEXT"),
    ("memory_edges", "valid_until", "INTEGER"),
    ("memory_edges", "confidence", "REAL NOT NULL DEFAULT 0.5"),
    ("backlog_items", "archived_at", "TEXT"),
    ("orch_handoffs", "event", "TEXT"),
    ("backlog_items", "branch", "TEXT"),
    ("backlog_items", "worktree_path", "TEXT"),
    ("backlog_items", "plan_note", "TEXT"),
    ("backlog_items", "public_id", "TEXT"),
    ("backlog_items", "effort", "INTEGER"),
    ("backlog_items", "user_request", "TEXT"),
    ("queued_requests", "user_authored", "INTEGER NOT NULL DEFAULT 0"),
    ("projects", "setup_command", "TEXT"),
    ("projects", "teardown_command", "TEXT"),
    ("projects", "worktree_copy_paths", "TEXT"),
    ("projects", "worktree_cache_node", "INTEGER NOT NULL DEFAULT 0"),
    ("projects", "worktree_cache_rust", "INTEGER NOT NULL DEFAULT 0"),
    ("projects", "verification_commands", "TEXT"),
    ("projects", "verification_max_attempts", "INTEGER NOT NULL DEFAULT 3"),
    ("orch_teams", "leader_agent", "TEXT"),
    ("messages", "usage", "TEXT"),
    ("messages", "task_result", "TEXT"),
    ("permission_rules", "last_used_at", "INTEGER"),
    ("backlog_items", "closed_at", "INTEGER"),
];

pub(super) fn migrate_v20_consolidate_post_baseline(tx: &Transaction) -> rusqlite::Result<()> {
    for schema in POST_BASELINE_TABLES {
        tx.execute_batch(schema)?;
    }
    ensure_columns(tx, POST_BASELINE_COLUMNS)?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS backlog_items_by_sprint ON backlog_items(project_id, sprint_id)",
    )?;
    add_message_channels(tx)?;
    make_orchestration_global(tx)?;
    migrate_flow(tx)?;
    backfill_done_closed_at(tx)?;
    tx.execute_batch("DROP TABLE IF EXISTS orch_rules")?;
    tx.execute_batch(&legacy_agent_sql())?;
    migrate_plan_artifacts(tx)?;
    migrate_micro_tasks(tx)?;
    migrate_artifact_documents(tx)?;
    ensure_column(tx, "artifact_documents", "item_id", "TEXT")?;
    ensure_column(tx, "artifact_documents", "execution_id", "INTEGER")?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS artifact_documents_by_item ON artifact_documents(project_id, item_id)",
    )?;
    migrate_search_fts(tx)
}

// O canal só é deduzido das mensagens antigas quando a coluna nasce aqui; banco que já a tinha não é reescrito.
fn add_message_channels(tx: &Transaction) -> rusqlite::Result<()> {
    let had_message_item_id: i64 = tx.query_row(HAS_COLUMN, ["messages", "item_id"], |row| row.get(0))?;
    ensure_column(tx, "messages", "item_id", "TEXT")?;
    tx.execute_batch("CREATE INDEX IF NOT EXISTS messages_by_item ON messages(project_id, item_id)")?;
    if had_message_item_id == 0 {
        backfill_agent_message_channels(tx)?;
    }
    Ok(())
}

pub(super) fn migrate_v21_message_pagination_indexes(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS messages_by_project_channel ON messages (project_id, channel_id, id);
         CREATE INDEX IF NOT EXISTS messages_by_project_item ON messages (project_id, item_id, id);",
    )
}

pub(super) fn migrate_v22_orch_events(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS orch_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            item_id TEXT,
            agent TEXT,
            kind TEXT NOT NULL,
            payload TEXT NOT NULL DEFAULT '{}',
            created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS orch_events_by_project ON orch_events (project_id, id DESC);
        CREATE INDEX IF NOT EXISTS orch_events_by_item ON orch_events (project_id, item_id, id DESC);",
    )
}

pub(super) fn migrate_v23_pty_workspace(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS pty_workspace_sessions (
            id TEXT PRIMARY KEY,
            position INTEGER NOT NULL,
            provider_id TEXT NOT NULL,
            model TEXT NOT NULL DEFAULT '',
            effort TEXT,
            cwd TEXT NOT NULL DEFAULT '',
            title TEXT NOT NULL DEFAULT '',
            live_title TEXT,
            cli_session_id TEXT,
            cols INTEGER NOT NULL DEFAULT 120,
            rows INTEGER NOT NULL DEFAULT 32,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS pty_workspace_sessions_order
            ON pty_workspace_sessions (position, created_at);
        CREATE TABLE IF NOT EXISTS pty_workspace_state (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            workspace_open INTEGER NOT NULL DEFAULT 0 CHECK (workspace_open IN (0,1)),
            dock_mode INTEGER NOT NULL DEFAULT 0 CHECK (dock_mode IN (0,1)),
            dock_fraction REAL NOT NULL DEFAULT 0.52,
            layout_mode TEXT NOT NULL DEFAULT 'auto' CHECK (layout_mode IN ('auto','columns')),
            focused_id TEXT,
            zoomed_id TEXT
        );",
    )
}

pub(super) fn migrate_v24_backlog_execution_style(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "backlog_items", "execution_style", "TEXT")
}

pub(super) fn migrate_v26_backlog_workspace_mode(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "backlog_items", "workspace_mode", "TEXT")
}

pub(super) fn migrate_v27_channel_instructions(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "channels", "instructions", "TEXT NOT NULL DEFAULT ''")
}

pub(super) fn migrate_v28_channel_team_and_archive(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "channels", "team_id", "TEXT")?;
    ensure_column(tx, "channels", "archived_at", "INTEGER")?;
    tx.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS channels_project_team_unique
            ON channels(project_id, team_id)
            WHERE team_id IS NOT NULL;",
    )
}

pub(super) fn migrate_v29_artifact_archived_at(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "artifact_documents", "archived_at", "INTEGER")?;
    ensure_column(tx, "artifacts", "archived_at", "INTEGER")?;
    ensure_column(tx, "memory_edges", "confidence", "REAL NOT NULL DEFAULT 0.5")
}

pub(super) fn migrate_v30_decision_questions(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "decisions", "questions", "TEXT NOT NULL DEFAULT '[]'")
}

pub(super) fn migrate_v31_project_worktree_and_gate(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "projects", "worktree_copy_paths", "TEXT")?;
    ensure_column(tx, "projects", "worktree_cache_node", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(tx, "projects", "worktree_cache_rust", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(tx, "projects", "verification_commands", "TEXT")?;
    ensure_column(tx, "projects", "verification_max_attempts", "INTEGER NOT NULL DEFAULT 3")
}

pub(super) fn migrate_v32_criterion_blocked(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "artifact_criteria", "blocked", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(tx, "artifact_criteria", "blocked_reason", "TEXT")
}

pub(super) fn migrate_v33_quick_runs_and_card_budget(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS quick_runs (
            id TEXT PRIMARY KEY,
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            prompt TEXT NOT NULL,
            agent TEXT NOT NULL,
            provider_id TEXT,
            model TEXT,
            worktree_path TEXT,
            branch TEXT,
            base_ref TEXT,
            status TEXT NOT NULL DEFAULT 'running',
            promoted_card_id TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_quick_runs_project
            ON quick_runs(project_id, updated_at DESC);",
    )?;
    ensure_column(tx, "backlog_items", "budget_usd", "REAL")?;
    ensure_column(tx, "backlog_items", "preferred_provider", "TEXT")?;
    ensure_column(tx, "backlog_items", "preferred_model", "TEXT")?;
    ensure_column(tx, "projects", "default_card_budget_usd", "REAL")
}

pub(super) fn migrate_v25_artifact_groups(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS artifact_groups (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL,
            seq INTEGER NOT NULL,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            color TEXT,
            sort_order INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY (project_id, id)
        );
        CREATE INDEX IF NOT EXISTS idx_artifact_groups_project
            ON artifact_groups(project_id, sort_order, updated_at DESC);",
    )?;
    ensure_column(tx, "artifact_documents", "group_id", "TEXT")
}

pub(super) fn migrate_v34_artifact_tabs_and_versions(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "artifact_documents", "tabs", "TEXT NOT NULL DEFAULT '[]'")?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS artifact_versions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            artifact_id TEXT NOT NULL,
            label TEXT NOT NULL DEFAULT '',
            title TEXT NOT NULL,
            summary TEXT NOT NULL DEFAULT '',
            body TEXT NOT NULL DEFAULT '',
            tabs TEXT NOT NULL DEFAULT '[]',
            author TEXT,
            created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_artifact_versions_doc
            ON artifact_versions(project_id, artifact_id, created_at DESC);",
    )
}

pub(super) fn migrate_v35_prototype_artifact_kind(tx: &Transaction) -> rusqlite::Result<()> {
    let sql: String = tx.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'artifact_documents'",
        [],
        |row| row.get(0),
    )?;
    if sql.contains("'prototipo'") {
        return Ok(());
    }
    tx.execute_batch("ALTER TABLE artifact_documents RENAME TO artifact_documents_v35_legacy;")?;
    tx.execute_batch(ARTIFACT_DOCUMENTS_SCHEMA)?;
    ensure_column(tx, "artifact_documents", "file_path", "TEXT")?;
    ensure_column(tx, "artifact_documents", "item_id", "TEXT")?;
    ensure_column(tx, "artifact_documents", "execution_id", "INTEGER")?;
    ensure_column(tx, "artifact_documents", "group_id", "TEXT")?;
    ensure_column(tx, "artifact_documents", "archived_at", "INTEGER")?;
    ensure_column(tx, "artifact_documents", "tabs", "TEXT NOT NULL DEFAULT '[]'")?;
    tx.execute_batch(
        "INSERT INTO artifact_documents
         (project_id, id, kind, seq, title, summary, body, file_path, tags, tabs, author, item_id, execution_id, group_id, archived_at, created_at, updated_at)
         SELECT project_id, id, kind, seq, title, summary, body, file_path, tags, tabs, author, item_id, execution_id, group_id, archived_at, created_at, updated_at
         FROM artifact_documents_v35_legacy;
         DROP TABLE artifact_documents_v35_legacy;
         CREATE INDEX IF NOT EXISTS artifact_documents_by_item ON artifact_documents(project_id, item_id);
         DROP TABLE IF EXISTS search_artifacts_fts;",
    )?;
    super::search_fts::ensure_fts_index(
        tx,
        "search_artifacts_fts",
        super::search_sql::SEARCH_ARTIFACTS_FTS_SQL,
        super::search_sql::SEARCH_ARTIFACTS_BACKFILL_SQL,
    )
}

pub(super) fn migrate_v36_inbox_acks(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(INBOX_ACKS_SCHEMA)
}

pub(super) fn migrate_v37_project_card_settings(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(PROJECT_CARD_SETTINGS_SCHEMA)
}

pub(super) fn migrate_v40_context_usage(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS context_usage (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            node_id TEXT NOT NULL,
            sent_count INTEGER NOT NULL DEFAULT 0,
            first_sent_at INTEGER NOT NULL,
            last_sent_at INTEGER NOT NULL,
            PRIMARY KEY (project_id, node_id)
        );",
    )
}

// A versão gravada antes do turno de um agente guarda o pedido e a resposta desse turno.
pub(super) fn migrate_v41_artifact_version_turns(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "artifact_versions", "turn_prompt", "TEXT")?;
    ensure_column(tx, "artifact_versions", "turn_response", "TEXT")
}

// Remove o limite de 100.000 caracteres especificamente para protótipos (frames HTML/SVG/imagens).
pub(super) fn migrate_v42_unlimited_prototype_body(tx: &Transaction) -> rusqlite::Result<()> {
    let sql: String = tx.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'artifact_documents'",
        [],
        |row| row.get(0),
    )?;
    if sql.contains("kind = 'prototipo' OR length(body)") {
        return Ok(());
    }
    tx.execute_batch("ALTER TABLE artifact_documents RENAME TO artifact_documents_v42_legacy;")?;
    tx.execute_batch(ARTIFACT_DOCUMENTS_SCHEMA)?;
    ensure_column(tx, "artifact_documents", "file_path", "TEXT")?;
    ensure_column(tx, "artifact_documents", "item_id", "TEXT")?;
    ensure_column(tx, "artifact_documents", "execution_id", "INTEGER")?;
    ensure_column(tx, "artifact_documents", "group_id", "TEXT")?;
    ensure_column(tx, "artifact_documents", "archived_at", "INTEGER")?;
    ensure_column(tx, "artifact_documents", "tabs", "TEXT NOT NULL DEFAULT '[]'")?;
    tx.execute_batch(
        "INSERT INTO artifact_documents
         (project_id, id, kind, seq, title, summary, body, file_path, tags, tabs, author, item_id, execution_id, group_id, archived_at, created_at, updated_at)
         SELECT project_id, id, kind, seq, title, summary, body, file_path, tags, tabs, author, item_id, execution_id, group_id, archived_at, created_at, updated_at
         FROM artifact_documents_v42_legacy;
         DROP TABLE artifact_documents_v42_legacy;
         CREATE INDEX IF NOT EXISTS artifact_documents_by_item ON artifact_documents(project_id, item_id);
         DROP TABLE IF EXISTS search_artifacts_fts;",
    )?;
    super::search_fts::ensure_fts_index(
        tx,
        "search_artifacts_fts",
        super::search_sql::SEARCH_ARTIFACTS_FTS_SQL,
        super::search_sql::SEARCH_ARTIFACTS_BACKFILL_SQL,
    )
}

pub(super) fn migrate_v39_memory_category(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "project_memories", "category", "TEXT")?;
    ensure_column(tx, "learning_suggestions", "category", "TEXT")
}

pub(super) fn migrate_v38_agent_card_sessions(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(AGENT_CARD_SESSIONS_SCHEMA)
}

// Reconcilia etapas de plano cujo critério já está marcado (done = 1) mas que foram rebaixadas para
// Backlog/Ready pelo antigo clear_child_review_gates, restaurando children_done e coluna do pai.
pub(super) fn migrate_v43_reconcile_done_plan_stages(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "UPDATE backlog_items
         SET \"column\" = 'In review'
         WHERE archived_at IS NULL
           AND parent IS NOT NULL
           AND \"column\" IN ('Backlog', 'Ready')
           AND EXISTS (
               SELECT 1
               FROM artifact_criteria c
               WHERE c.project_id = backlog_items.project_id
                 AND c.done = 1
                 AND c.id LIKE 'c%'
                 AND c.artifact_id = 'plano-' || backlog_items.parent
                 AND backlog_items.id = c.artifact_id || '.' || substr(c.id, 2)
           );

         UPDATE backlog_items
         SET children_total = (
                 SELECT NULLIF(COUNT(*), 0)
                 FROM backlog_items AS child
                 WHERE child.project_id = backlog_items.project_id
                   AND child.parent = backlog_items.id
                   AND child.archived_at IS NULL
             ),
             children_done = (
                 SELECT CASE WHEN COUNT(*) = 0 THEN NULL ELSE SUM(child.\"column\" IN ('Done', 'In review')) END
                 FROM backlog_items AS child
                 WHERE child.project_id = backlog_items.project_id
                   AND child.parent = backlog_items.id
                   AND child.archived_at IS NULL
             )
         WHERE archived_at IS NULL
           AND EXISTS (
               SELECT 1
               FROM backlog_items AS child
               WHERE child.project_id = backlog_items.project_id
                 AND child.parent = backlog_items.id
                 AND child.archived_at IS NULL
           );

         UPDATE backlog_items
         SET \"column\" = 'In review'
         WHERE archived_at IS NULL
           AND parent IS NULL
           AND \"column\" = 'In progress'
           AND children_total IS NOT NULL
           AND children_total > 0
           AND children_done = children_total;",
    )
}

pub(super) fn migrate_v44_memory_evidence(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(MEMORY_EVIDENCE_SCHEMA)
}
