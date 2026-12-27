use rusqlite::{params, Row};
use serde::Serialize;

use super::connection::Db;
use crate::events::DecisionQuestion;
use super::error::DbError;

const DECISION_COLUMNS: &str =
    "id, project_id, item_id, agent, kind, title, detail, options, request, channel_id, created_at, resolved_at, answer, questions";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredDecision {
    pub id: i64,
    pub project_id: i64,
    pub item_id: Option<String>,
    pub agent: String,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub options: Vec<String>,
    pub request: String,
    pub channel_id: Option<i64>,
    pub created_at: i64,
    pub resolved_at: Option<i64>,
    pub answer: Option<String>,
    pub questions: Vec<DecisionQuestion>,
}

pub struct NewDecision<'a> {
    pub project_id: i64,
    pub item_id: Option<&'a str>,
    pub agent: &'a str,
    pub kind: &'a str,
    pub title: &'a str,
    pub detail: &'a str,
    pub options: &'a [String],
    pub questions: &'a [DecisionQuestion],
    pub request: &'a str,
    pub channel_id: Option<i64>,
    pub created_at: i64,
}

fn decision_from_row(row: &Row<'_>) -> rusqlite::Result<StoredDecision> {
    let options: String = row.get(7)?;
    let questions: String = row.get(13)?;
    Ok(StoredDecision {
        id: row.get(0)?,
        project_id: row.get(1)?,
        item_id: row.get(2)?,
        agent: row.get(3)?,
        kind: row.get(4)?,
        title: row.get(5)?,
        detail: row.get(6)?,
        // Opções ilegíveis não podem esconder a decisão: ela volta sem opções e o usuário ainda responde por texto.
        options: serde_json::from_str(&options).unwrap_or_default(),
        request: row.get(8)?,
        channel_id: row.get(9)?,
        created_at: row.get(10)?,
        resolved_at: row.get(11)?,
        answer: row.get(12)?,
        // Perguntas ilegíveis viram decisão comum: o usuário ainda responde por texto.
        questions: serde_json::from_str(&questions).unwrap_or_default(),
    })
}

impl Db {
    pub fn insert_decision(&self, decision: &NewDecision<'_>) -> Result<i64, DbError> {
        let options = serde_json::to_string(decision.options)
            .map_err(|error| DbError::DecisionData(error.to_string()))?;
        let questions = serde_json::to_string(decision.questions)
            .map_err(|error| DbError::DecisionData(error.to_string()))?;
        let conn = self.conn()?;
        let inserted = conn.execute(
            "INSERT INTO decisions(project_id, item_id, agent, kind, title, detail, options, request, channel_id, created_at, questions) \
             SELECT id, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11 FROM projects WHERE id = ?1",
            params![
                decision.project_id,
                decision.item_id,
                decision.agent,
                decision.kind,
                decision.title,
                decision.detail,
                options,
                decision.request,
                decision.channel_id,
                decision.created_at,
                questions,
            ],
        )?;
        if inserted == 0 {
            return Err(DbError::ProjectNotFound(decision.project_id));
        }
        Ok(conn.last_insert_rowid())
    }

    pub fn update_open_decision(
        &self,
        id: i64,
        kind: &str,
        title: &str,
        detail: &str,
        options: &[String],
        questions: &[DecisionQuestion],
    ) -> Result<(), DbError> {
        let options = serde_json::to_string(options)
            .map_err(|error| DbError::DecisionData(error.to_string()))?;
        let questions = serde_json::to_string(questions)
            .map_err(|error| DbError::DecisionData(error.to_string()))?;
        let conn = self.conn()?;
        conn.execute(
            "UPDATE decisions SET kind = ?2, title = ?3, detail = ?4, options = ?5, questions = ?6 \
             WHERE id = ?1 AND resolved_at IS NULL",
            params![id, kind, title, detail, options, questions],
        )?;
        Ok(())
    }

    // Resposta vazia é a decisão dispensada: some das pendentes sem texto de resposta.
    pub fn resolve_decision(&self, id: i64, answer: Option<&str>, resolved_at: i64) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE decisions SET resolved_at = ?2, answer = ?3 WHERE id = ?1 AND resolved_at IS NULL",
            params![id, resolved_at, answer],
        )?;
        Ok(())
    }

    pub fn open_decisions(&self) -> Result<Vec<StoredDecision>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT {DECISION_COLUMNS} FROM decisions WHERE resolved_at IS NULL ORDER BY id"
        ))?;
        let rows = statement.query_map([], decision_from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // Decisão respondida fica no histórico da conversa; dispensada ou fechada sem resposta (answer nulo) não.
    pub fn answered_decisions(&self, project_id: Option<i64>, limit: i64) -> Result<Vec<StoredDecision>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT {DECISION_COLUMNS} FROM ( \
                 SELECT {DECISION_COLUMNS} FROM decisions \
                 WHERE resolved_at IS NOT NULL AND answer IS NOT NULL \
                   AND (?1 IS NULL OR project_id = ?1) \
                 ORDER BY id DESC LIMIT ?2 \
             ) ORDER BY id"
        ))?;
        let rows = statement.query_map(
            params![project_id, limit],
            decision_from_row,
        )?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn item_decisions_since(
        &self,
        project_id: i64,
        item_ids: &[String],
        since: i64,
    ) -> Result<Vec<StoredDecision>, DbError> {
        let conn = self.read_conn()?;
        let ids = serde_json::to_string(item_ids).map_err(|error| DbError::DecisionData(error.to_string()))?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT {DECISION_COLUMNS} FROM decisions \
             WHERE project_id = ?1 AND item_id IN (SELECT value FROM json_each(?2)) AND created_at >= ?3 \
             ORDER BY id"
        ))?;
        let rows = statement.query_map(params![project_id, ids, since], decision_from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    // Decisões de um card sem execução (ex.: triagem) também precisam fechar quando o card é parado.
    pub fn dismiss_item_decisions(&self, project_id: i64, item_id: &str, resolved_at: i64) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE decisions SET resolved_at = ?3 WHERE project_id = ?1 AND item_id = ?2 AND resolved_at IS NULL",
            params![project_id, item_id, resolved_at],
        )?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "../../tests/decisions_db_tests.rs"]
mod tests;
