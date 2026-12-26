use rusqlite::Transaction;

use super::columns::HAS_COLUMN;

pub(super) fn migrate_v44_project_scoped_agents_flows(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS project_roles (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 500),
            instructions TEXT NOT NULL DEFAULT '' CHECK (length(instructions) <= 4000),
            created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            PRIMARY KEY (project_id, id)
        );

        CREATE TABLE IF NOT EXISTS project_agents (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL,
            name TEXT NOT NULL,
            role TEXT NOT NULL,
            role_id TEXT,
            avatar TEXT NOT NULL,
            cli TEXT NOT NULL,
            model TEXT NOT NULL,
            model_tier TEXT,
            reasoning_effort TEXT,
            follow_default_llm INTEGER NOT NULL DEFAULT 1,
            fallback TEXT NOT NULL DEFAULT '[]',
            command TEXT NOT NULL DEFAULT '',
            builtin INTEGER NOT NULL DEFAULT 0,
            extra_instructions TEXT NOT NULL DEFAULT '',
            title TEXT,
            description TEXT,
            chat_color TEXT,
            extra_dirs TEXT NOT NULL DEFAULT '[]',
            notification_mode TEXT NOT NULL DEFAULT 'default',
            backup_mode TEXT NOT NULL DEFAULT 'global',
            created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            PRIMARY KEY (project_id, id)
        );",
    )?;

    let already_scoped: i64 =
        tx.query_row(HAS_COLUMN, ["orch_teams", "project_id"], |row| row.get(0))?;
    if already_scoped > 0 {
        return Ok(());
    }

    // Rename legacy global orchestration tables.
    tx.execute_batch(
        "ALTER TABLE orch_flow_edges RENAME TO orch_flow_edges_v44_legacy;
         ALTER TABLE orch_flow_gateways RENAME TO orch_flow_gateways_v44_legacy;
         ALTER TABLE orch_placements RENAME TO orch_placements_v44_legacy;
         ALTER TABLE orch_teams RENAME TO orch_teams_v44_legacy;
         ALTER TABLE orch_layers RENAME TO orch_layers_v44_legacy;
         ALTER TABLE orch_settings RENAME TO orch_settings_v44_legacy;
         DROP INDEX IF EXISTS orch_flow_start;",
    )?;

    // Recreate orchestration tables scoped by project_id.
    tx.execute_batch(
        "CREATE TABLE orch_settings (
            project_id INTEGER PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
            enforcement TEXT NOT NULL CHECK (enforcement IN ('off','on')),
            leader_agent TEXT NOT NULL,
            step_mode TEXT NOT NULL CHECK (step_mode IN ('lotes','livre')),
            human_gate TEXT NOT NULL CHECK (human_gate IN ('lote','fim','nunca')),
            max_parallel INTEGER NOT NULL CHECK (max_parallel BETWEEN 1 AND 8),
            pair_turn_limit INTEGER NOT NULL CHECK (pair_turn_limit BETWEEN 1 AND 50),
            task_turn_limit INTEGER NOT NULL CHECK (task_turn_limit BETWEEN 5 AND 200),
            worktree_policy TEXT NOT NULL CHECK (worktree_policy IN ('sempre','paralelo','nunca'))
        );

        CREATE TABLE orch_layers (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL CHECK (id <> 'voce'),
            name TEXT NOT NULL,
            description TEXT NOT NULL,
            position INTEGER NOT NULL,
            kind TEXT NOT NULL CHECK (kind IN ('planejar','implementar','revisar','pesquisar','livre')),
            instructions TEXT NOT NULL CHECK (length(instructions) <= 4000),
            PRIMARY KEY (project_id, id)
        );

        CREATE TABLE orch_teams (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL,
            name TEXT NOT NULL,
            position INTEGER NOT NULL,
            leader_agent TEXT,
            instructions TEXT NOT NULL DEFAULT '' CHECK (length(instructions) <= 4000),
            final_validation TEXT NOT NULL DEFAULT 'manual' CHECK (final_validation IN ('manual','automatica')),
            start_x REAL,
            start_y REAL,
            end_x REAL,
            end_y REAL,
            judge_full_flow INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (project_id, id)
        );

        CREATE TABLE orch_placements (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            agent_id TEXT NOT NULL,
            team_id TEXT NOT NULL,
            layer_id TEXT NOT NULL,
            instructions TEXT NOT NULL CHECK (length(instructions) <= 4000),
            max_instances INTEGER NOT NULL CHECK (max_instances BETWEEN 1 AND 4),
            pos_x REAL NOT NULL DEFAULT 300.0,
            pos_y REAL NOT NULL DEFAULT 120.0,
            criteria TEXT NOT NULL DEFAULT '' CHECK (length(criteria) <= 4000),
            max_worktrees INTEGER CHECK (max_worktrees IS NULL OR max_worktrees BETWEEN 1 AND 4),
            PRIMARY KEY (project_id, agent_id),
            FOREIGN KEY (project_id, team_id) REFERENCES orch_teams(project_id, id),
            FOREIGN KEY (project_id, layer_id) REFERENCES orch_layers(project_id, id)
        );

        CREATE TABLE orch_flow_gateways (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL CHECK (id LIKE 'gw-%'),
            team_id TEXT NOT NULL,
            kind TEXT NOT NULL CHECK (kind IN ('paralelo','exclusivo')),
            pos_x REAL NOT NULL,
            pos_y REAL NOT NULL,
            PRIMARY KEY (project_id, id),
            FOREIGN KEY (project_id, team_id) REFERENCES orch_teams(project_id, id) ON DELETE CASCADE
        );

        CREATE TABLE orch_flow_edges (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            team_id TEXT NOT NULL,
            from_node TEXT NOT NULL,
            to_node TEXT NOT NULL,
            link TEXT NOT NULL DEFAULT 'fluxo' CHECK (link IN ('fluxo','comunicacao')),
            sync_mode TEXT NOT NULL DEFAULT 'sincrona' CHECK (sync_mode IN ('sincrona','assincrona')),
            when_event TEXT NOT NULL CHECK (when_event IN ('plano_aprovado','tarefa_concluida','revisao_reprovou','testes_falharam','revisao_aprovou','pedido_de_ajuda')),
            is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0,1)),
            action TEXT NOT NULL CHECK (action IN ('delegar','devolver','escalar','consultar')),
            kind TEXT NOT NULL CHECK (kind IN ('planejar','implementar','testar','revisar','pesquisar')),
            turn_limit INTEGER CHECK (turn_limit IS NULL OR turn_limit BETWEEN 1 AND 50),
            curve REAL NOT NULL DEFAULT 0,
            instructions TEXT NOT NULL DEFAULT '' CHECK (length(instructions) <= 4000),
            position INTEGER NOT NULL,
            CHECK (from_node <> to_node),
            CHECK (to_node <> '__inicio'),
            CHECK (from_node <> '__fim'),
            CHECK ((action = 'escalar') = (to_node = '__fim')),
            UNIQUE (project_id, team_id, from_node, to_node),
            FOREIGN KEY (project_id, team_id) REFERENCES orch_teams(project_id, id) ON DELETE CASCADE
        );

        CREATE UNIQUE INDEX IF NOT EXISTS orch_flow_start
            ON orch_flow_edges(project_id, team_id)
            WHERE from_node = '__inicio';",
    )?;

    // Clone the existing global orchestration snapshot into every existing project so zero data is lost.
    tx.execute_batch(
        "INSERT INTO orch_settings (project_id, enforcement, leader_agent, step_mode, human_gate,
            max_parallel, pair_turn_limit, task_turn_limit, worktree_policy)
         SELECT p.id, s.enforcement, s.leader_agent, s.step_mode, s.human_gate,
            s.max_parallel, s.pair_turn_limit, s.task_turn_limit, s.worktree_policy
         FROM projects p CROSS JOIN orch_settings_v44_legacy s;

         INSERT INTO orch_layers (project_id, id, name, description, position, kind, instructions)
         SELECT p.id, l.id, l.name, l.description, l.position, l.kind, l.instructions
         FROM projects p CROSS JOIN orch_layers_v44_legacy l;

         INSERT INTO orch_teams (project_id, id, name, position, leader_agent, instructions,
            final_validation, start_x, start_y, end_x, end_y, judge_full_flow)
         SELECT p.id, t.id, t.name, t.position, t.leader_agent, t.instructions,
            t.final_validation, t.start_x, t.start_y, t.end_x, t.end_y, t.judge_full_flow
         FROM projects p CROSS JOIN orch_teams_v44_legacy t;

         INSERT INTO orch_placements (project_id, agent_id, team_id, layer_id, instructions,
            max_instances, pos_x, pos_y, criteria, max_worktrees)
         SELECT p.id, pl.agent_id, pl.team_id, pl.layer_id, pl.instructions,
            pl.max_instances, pl.pos_x, pl.pos_y, pl.criteria, pl.max_worktrees
         FROM projects p CROSS JOIN orch_placements_v44_legacy pl;

         INSERT INTO orch_flow_gateways (project_id, id, team_id, kind, pos_x, pos_y)
         SELECT p.id, g.id, g.team_id, g.kind, g.pos_x, g.pos_y
         FROM projects p CROSS JOIN orch_flow_gateways_v44_legacy g;

         INSERT INTO orch_flow_edges (project_id, team_id, from_node, to_node, link, sync_mode,
            when_event, is_default, action, kind, turn_limit, curve, instructions, position)
         SELECT p.id, e.team_id, e.from_node, e.to_node, e.link, e.sync_mode,
            e.when_event, e.is_default, e.action, e.kind, e.turn_limit, e.curve, e.instructions, e.position
         FROM projects p CROSS JOIN orch_flow_edges_v44_legacy e;

         DROP TABLE orch_flow_edges_v44_legacy;
         DROP TABLE orch_flow_gateways_v44_legacy;
         DROP TABLE orch_placements_v44_legacy;
         DROP TABLE orch_teams_v44_legacy;
         DROP TABLE orch_layers_v44_legacy;
         DROP TABLE orch_settings_v44_legacy;",
    )?;

    Ok(())
}

pub(super) fn migrate_v45_ephemeral_work(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS ephemeral_rooms (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL CHECK (kind IN ('chat','channel')),
            title TEXT NOT NULL,
            project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL,
            members TEXT NOT NULL DEFAULT '[]',
            instructions TEXT NOT NULL DEFAULT '',
            auto_cleanup_hours INTEGER,
            created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            last_activity_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
        );

        CREATE TABLE IF NOT EXISTS ephemeral_messages (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            room_id TEXT NOT NULL REFERENCES ephemeral_rooms(id) ON DELETE CASCADE,
            from_agent TEXT NOT NULL,
            to_agent TEXT NOT NULL,
            text TEXT NOT NULL,
            activity TEXT,
            usage TEXT,
            created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
        );

        CREATE INDEX IF NOT EXISTS ephemeral_messages_by_room
            ON ephemeral_messages(room_id, id);

        CREATE TABLE IF NOT EXISTS ephemeral_sessions (
            room_id TEXT NOT NULL REFERENCES ephemeral_rooms(id) ON DELETE CASCADE,
            agent TEXT NOT NULL,
            session_id TEXT NOT NULL,
            updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            PRIMARY KEY (room_id, agent)
        );",
    )
}

pub(super) fn migrate_v46_ephemeral_provider_and_saved(tx: &Transaction) -> rusqlite::Result<()> {
    super::columns::ensure_column(tx, "ephemeral_rooms", "is_temporary", "INTEGER NOT NULL DEFAULT 1")?;
    super::columns::ensure_column(tx, "ephemeral_rooms", "provider_id", "TEXT")?;
    super::columns::ensure_column(tx, "ephemeral_rooms", "model", "TEXT")
}

pub(super) fn migrate_v59_ephemeral_reasoning_effort(tx: &Transaction) -> rusqlite::Result<()> {
    super::columns::ensure_column(tx, "ephemeral_rooms", "reasoning_effort", "TEXT")
}

pub(super) fn migrate_v60_ephemeral_runs(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS ephemeral_runs (
            room_id TEXT PRIMARY KEY REFERENCES ephemeral_rooms(id) ON DELETE CASCADE,
            text TEXT NOT NULL,
            cwd_override TEXT,
            execution_mode TEXT,
            agent_id TEXT,
            agent_name TEXT,
            provider_id TEXT,
            model TEXT,
            state TEXT NOT NULL CHECK (state IN ('em_andamento','interrompido')),
            started_at INTEGER NOT NULL DEFAULT 0,
            ended_at INTEGER
        );

        CREATE INDEX IF NOT EXISTS ephemeral_runs_by_state
            ON ephemeral_runs(state);",
    )
}

pub(super) fn migrate_v61_ephemeral_progress(tx: &Transaction) -> rusqlite::Result<()> {
    super::columns::ensure_column(tx, "ephemeral_runs", "partial_text", "TEXT")?;
    super::columns::ensure_column(tx, "ephemeral_runs", "partial_activity", "TEXT")?;
    super::columns::ensure_column(tx, "ephemeral_runs", "partial_posted", "INTEGER NOT NULL DEFAULT 0")
}
