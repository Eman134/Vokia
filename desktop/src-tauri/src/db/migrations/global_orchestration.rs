use rusqlite::{OptionalExtension, Transaction};

use super::columns::{table_exists, HAS_COLUMN};
use super::runner::SCHEMA;

// orch_rules só existe aqui para migrar: o banco por projeto ainda a tem, e a migração do fluxo a lê antes de apagá-la.
pub(super) const ORCH_RULES_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS orch_rules (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        from_layer TEXT NOT NULL REFERENCES orch_layers(id) ON DELETE CASCADE,
        to_layer TEXT NOT NULL,
        when_event TEXT NOT NULL,
        action TEXT NOT NULL,
        kind TEXT NOT NULL,
        exec_mode TEXT NOT NULL,
        return_limit INTEGER NOT NULL,
        position INTEGER NOT NULL,
        UNIQUE (from_layer, to_layer)
    );
";

pub(super) const ORCH_TABLES: [&str; 5] = [
    "orch_settings",
    "orch_layers",
    "orch_teams",
    "orch_placements",
    "orch_rules",
];

// Projeto de origem da orquestração global: o selecionado, senão o fixado, senão o menor id; os demais são descartados.
pub(super) const ORCH_SOURCE_PROJECT_SQL: &str = "
    SELECT s.project_id FROM orch_settings s JOIN projects p ON p.id = s.project_id
    ORDER BY p.selected DESC, p.pinned DESC, p.id LIMIT 1
";

// Ember não ocupa posição nem lidera: o que o dado antigo guardava dele não é copiado.
pub(super) const ORCH_COPY_SQL: &str = "
    INSERT INTO orch_settings (id, enforcement, leader_agent, step_mode, human_gate, max_parallel,
        pair_turn_limit, task_turn_limit, worktree_policy)
        SELECT 1, enforcement, CASE WHEN leader_agent = 'ember' THEN 'axiom' ELSE leader_agent END,
            step_mode, human_gate, max_parallel, pair_turn_limit, task_turn_limit, worktree_policy
        FROM orch_settings_legacy WHERE project_id = {project_id};
    INSERT INTO orch_layers (id, name, description, position, kind, instructions)
        SELECT id, name, description, position, kind, instructions
        FROM orch_layers_legacy WHERE project_id = {project_id};
    INSERT INTO orch_teams (id, name, position, leader_agent)
        SELECT id, name, position, CASE WHEN leader_agent = 'ember' THEN NULL ELSE leader_agent END
        FROM orch_teams_legacy WHERE project_id = {project_id};
    INSERT INTO orch_placements (agent_id, team_id, layer_id, instructions, max_instances)
        SELECT agent_id, team_id, layer_id, instructions, max_instances
        FROM orch_placements_legacy WHERE project_id = {project_id} AND agent_id <> 'ember';
    INSERT INTO orch_rules (id, from_layer, to_layer, when_event, action, kind, exec_mode, return_limit, position)
        SELECT id, from_layer, to_layer, when_event, action, kind, exec_mode, return_limit, position
        FROM orch_rules_legacy WHERE project_id = {project_id};
";

// Banco de versão anterior guarda a orquestração por projeto, ainda com orch_rules: é a tabela que o separa do
// formato atual, também escopado por projeto. Reabrir o app não repete nada. schema.sql recria as tabelas globais porque os nomes ficam livres.
pub(super) fn make_orchestration_global(tx: &Transaction) -> rusqlite::Result<()> {
    let per_project: i64 =
        tx.query_row(HAS_COLUMN, ["orch_layers", "project_id"], |row| row.get(0))?;
    if per_project == 0 || !table_exists(tx, "orch_rules")? {
        return Ok(());
    }
    let source: Option<i64> = tx
        .query_row(ORCH_SOURCE_PROJECT_SQL, [], |row| row.get(0))
        .optional()?;
    for table in ORCH_TABLES {
        tx.execute_batch(&format!("ALTER TABLE {table} RENAME TO {table}_legacy"))?;
    }
    tx.execute_batch(SCHEMA)?;
    tx.execute_batch(ORCH_RULES_SCHEMA)?;
    if let Some(project_id) = source {
        tx.execute_batch(&ORCH_COPY_SQL.replace("{project_id}", &project_id.to_string()))?;
    }
    for table in ORCH_TABLES.iter().rev() {
        tx.execute_batch(&format!("DROP TABLE {table}_legacy"))?;
    }
    Ok(())
}
