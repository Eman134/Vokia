use rusqlite::Transaction;

use super::columns::{ensure_column, ensure_columns, table_exists};
use super::flow_schema::{FLOW_FROM_RULES_SQL, FLOW_POSITIONS_SQL, FLOW_SCHEMA, FLOW_START_FROM_LEADERS_SQL, TASK_STAGE_SCHEMA};
use super::runner::SCHEMA;
use super::super::orchestration::{FLOW_END, FLOW_START, INSERT_EDGE_SQL};

pub(super) fn with_flow_nodes(sql: &str) -> String {
    sql.replace("{start}", FLOW_START)
        .replace("{end}", FLOW_END)
}

// Roda uma vez, enquanto orch_flow_gateways ainda não existe: as regras de camada e os líderes viram arestas (e gateways)
// e os agentes ganham posição. As arestas de antes dos gateways eram só derivadas das regras, então são refeitas.
// Depois disso o fluxo é só do usuário, então reabrir o app não recria nada. orch_rules continua até a política ler as arestas.
pub(super) struct ParallelSender {
    pub(super) team_id: String,
    pub(super) agent_id: String,
    pub(super) pos_y: f64,
    pub(super) when_event: String,
    pub(super) action: String,
    pub(super) kind: String,
    pub(super) to_layer: String,
    pub(super) return_limit: i64,
}

pub(super) fn insert_migrated_edge(
    tx: &Transaction,
    team_id: &str,
    from_node: &str,
    to_node: &str,
    rule: (&str, &str, &str, Option<i64>),
) -> rusqlite::Result<()> {
    let (when_event, action, kind, turn_limit) = rule;
    tx.execute(
        INSERT_EDGE_SQL,
        rusqlite::params![
            team_id, from_node, to_node, "fluxo", "sincrona", when_event, false, action, kind,
            turn_limit, 0.0, ""
        ],
    )?;
    Ok(())
}

const PARALLEL_SENDERS_SQL: &str = "SELECT a.team_id, a.agent_id, a.pos_y, r.when_event, r.action, r.kind, r.to_layer, r.return_limit \
     FROM orch_rules r JOIN orch_placements a ON a.layer_id = r.from_layer \
     WHERE r.exec_mode = 'paralelo' AND r.to_layer <> 'voce' ORDER BY r.position, a.agent_id";
const LAYER_DESTINATIONS_SQL: &str = "SELECT agent_id, pos_x, pos_y FROM orch_placements \
     WHERE layer_id = ?1 AND team_id = ?2 ORDER BY agent_id";
const MIN_PARALLEL_DESTINATIONS: usize = 2;

struct Destination {
    agent_id: String,
    pos_x: f64,
    pos_y: f64,
}

impl ParallelSender {
    fn load_all(tx: &Transaction) -> rusqlite::Result<Vec<ParallelSender>> {
        let mut statement = tx.prepare(PARALLEL_SENDERS_SQL)?;
        let rows = statement.query_map([], |row| {
            Ok(ParallelSender {
                team_id: row.get(0)?,
                agent_id: row.get(1)?,
                pos_y: row.get(2)?,
                when_event: row.get(3)?,
                action: row.get(4)?,
                kind: row.get(5)?,
                to_layer: row.get(6)?,
                return_limit: row.get(7)?,
            })
        })?;
        rows.collect()
    }

    fn destinations(&self, tx: &Transaction) -> rusqlite::Result<Vec<Destination>> {
        let mut statement = tx.prepare(LAYER_DESTINATIONS_SQL)?;
        let rows = statement.query_map([&self.to_layer, &self.team_id], |row| {
            Ok(Destination { agent_id: row.get(0)?, pos_x: row.get(1)?, pos_y: row.get(2)? })
        })?;
        rows.collect()
    }

    // O gateway fica a meio caminho entre o remetente e o centro dos destinos.
    fn route_through_gateway(
        &self,
        tx: &Transaction,
        gateway: &str,
        destinations: &[Destination],
    ) -> rusqlite::Result<()> {
        let count = destinations.len() as f64;
        let center_x = destinations.iter().map(|d| d.pos_x).sum::<f64>() / count;
        let center_y = destinations.iter().map(|d| d.pos_y).sum::<f64>() / count;
        tx.execute(
            "INSERT INTO orch_flow_gateways (id, team_id, kind, pos_x, pos_y) VALUES (?1, ?2, 'paralelo', ?3, ?4)",
            rusqlite::params![gateway, self.team_id, center_x, (self.pos_y + center_y) / 2.0],
        )?;
        let turn_limit = (self.action == "devolver").then_some(self.return_limit);
        insert_migrated_edge(
            tx,
            &self.team_id,
            &self.agent_id,
            gateway,
            (&self.when_event, &self.action, &self.kind, turn_limit),
        )?;
        for destination in destinations {
            insert_migrated_edge(
                tx,
                &self.team_id,
                gateway,
                &destination.agent_id,
                ("tarefa_concluida", "delegar", &self.kind, None),
            )?;
        }
        Ok(())
    }
}

// Regra em paralelo para 2 ou mais agentes do time: o remetente liga a um gateway paralelo, e o gateway entrega a cada destino.
pub(super) fn migrate_parallel_rules(tx: &Transaction) -> rusqlite::Result<()> {
    let mut next_gateway = 1;
    for sender in ParallelSender::load_all(tx)? {
        let destinations = sender.destinations(tx)?;
        if destinations.len() < MIN_PARALLEL_DESTINATIONS {
            continue;
        }
        let gateway = format!("gw-{next_gateway}");
        next_gateway += 1;
        sender.route_through_gateway(tx, &gateway, &destinations)?;
    }
    Ok(())
}

// A tabela antiga só aceitava delegar, devolver e escalar, e não guardava a seta da passagem: ela é refeita com as
// linhas antigas copiadas (edge_id nulo). Roda só enquanto a restrição antiga existir.
pub(super) fn rebuild_handoffs_with_flow(tx: &Transaction) -> rusqlite::Result<()> {
    let definition: String = tx.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'orch_handoffs'",
        [],
        |row| row.get(0),
    )?;
    if definition.contains("'consultar'") {
        return Ok(());
    }
    tx.execute_batch(
        "ALTER TABLE orch_handoffs RENAME TO orch_handoffs_legacy;
         DROP INDEX IF EXISTS orch_handoffs_by_project;",
    )?;
    tx.execute_batch(SCHEMA)?;
    tx.execute_batch(
        "INSERT INTO orch_handoffs (id, project_id, run_id, from_agent, to_agent, from_layer, to_layer,
            action, kind, item_id, return_count, message_id, created_at, event)
            SELECT id, project_id, run_id, from_agent, to_agent, from_layer, to_layer,
                action, kind, item_id, return_count, message_id, created_at, event
            FROM orch_handoffs_legacy;
         DROP TABLE orch_handoffs_legacy;",
    )
}

const FLOW_LAYOUT_COLUMNS: &[(&str, &str, &str)] = &[
    ("orch_placements", "pos_x", "REAL NOT NULL DEFAULT 0"),
    ("orch_placements", "pos_y", "REAL NOT NULL DEFAULT 0"),
    ("orch_placements", "criteria", "TEXT NOT NULL DEFAULT '' CHECK (length(criteria) <= 4000)"),
    (
        "orch_placements",
        "max_worktrees",
        "INTEGER CHECK (max_worktrees IS NULL OR max_worktrees BETWEEN 1 AND 8)",
    ),
    ("orch_teams", "start_x", "REAL"),
    ("orch_teams", "start_y", "REAL"),
    ("orch_teams", "end_x", "REAL"),
    ("orch_teams", "end_y", "REAL"),
    (
        "orch_teams",
        "final_validation",
        "TEXT NOT NULL DEFAULT 'manual' CHECK (final_validation IN ('manual','automatica'))",
    ),
    ("orch_teams", "judge_full_flow", "INTEGER NOT NULL DEFAULT 0 CHECK (judge_full_flow IN (0,1))"),
];

const CARD_CYCLE_COLUMNS: &[(&str, &str, &str)] = &[
    ("backlog_items", "closed_by", "TEXT"),
    ("backlog_items", "auto_attempts", "INTEGER NOT NULL DEFAULT 0"),
    ("backlog_items", "cycle_started_at", "INTEGER"),
];

pub(super) fn migrate_flow(tx: &Transaction) -> rusqlite::Result<()> {
    let migrated = table_exists(tx, "orch_flow_gateways")?;
    ensure_columns(tx, FLOW_LAYOUT_COLUMNS)?;
    tx.execute_batch(TASK_STAGE_SCHEMA)?;
    ensure_columns(tx, CARD_CYCLE_COLUMNS)?;
    rebuild_handoffs_with_flow(tx)?;
    tx.execute_batch(&with_flow_nodes(FLOW_SCHEMA))?;
    ensure_column(
        tx,
        "orch_flow_edges",
        "instructions",
        "TEXT NOT NULL DEFAULT '' CHECK (length(instructions) <= 4000)",
    )?;
    if migrated || !table_exists(tx, "orch_rules")? {
        return Ok(());
    }
    tx.execute_batch("DELETE FROM orch_flow_edges")?;
    tx.execute_batch(FLOW_POSITIONS_SQL)?;
    tx.execute_batch(&with_flow_nodes(FLOW_FROM_RULES_SQL))?;
    migrate_parallel_rules(tx)?;
    tx.execute_batch(&with_flow_nodes(FLOW_START_FROM_LEADERS_SQL))
}
