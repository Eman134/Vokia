use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::claude::{TurnActivity, TurnUsage};
use crate::events::{Agent, RequestProposal, Speaker, VokiaEvent};

use super::answered_history::clear_answered_history;
use super::connection::Db;
use super::error::DbError;

const HISTORY_LIMIT: i64 = 500;
// O #geral é o canal 0; channel_id nulo é a conversa direta com um agente.
pub const GENERAL_CHANNEL_ID: i64 = 0;

// O cartão de conclusão vai na própria tabela de mensagens: a ordem por id e o clear_messages valem para ele também.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoredTaskResult {
    pub objective: String,
    pub concluded: bool,
    pub turns: i64,
    pub agents: Vec<Agent>,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClearConversationScope {
    pub kind: Option<String>,
    pub agent: Option<String>,
    pub channel_id: Option<i64>,
    pub item_id: Option<String>,
    #[serde(default)]
    pub item_ids: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct ReferencedMessage {
    pub id: i64,
    pub from: String,
    pub to: String,
    pub text: String,
    pub time: i64,
}

impl Db {
    pub fn find_message_by_ref(
        &self,
        project_id: i64,
        time: i64,
        id: Option<i64>,
    ) -> Result<Option<ReferencedMessage>, DbError> {
        let conn = self.conn()?;
        if let Some(msg_id) = id {
            return conn
                .query_row(
                    "SELECT id, from_agent, to_agent, text, time FROM messages WHERE project_id = ?1 AND id = ?2 LIMIT 1",
                    params![project_id, msg_id],
                    |row| {
                        Ok(ReferencedMessage {
                            id: row.get(0)?,
                            from: row.get(1)?,
                            to: row.get(2)?,
                            text: row.get(3)?,
                            time: row.get(4)?,
                        })
                    },
                )
                .optional()
                .map_err(Into::into);
        }
        conn.query_row(
            "SELECT id, from_agent, to_agent, text, time FROM messages WHERE project_id = ?1 AND time = ?2 ORDER BY id DESC LIMIT 1",
            params![project_id, time],
            |row| {
                Ok(ReferencedMessage {
                    id: row.get(0)?,
                    from: row.get(1)?,
                    to: row.get(2)?,
                    text: row.get(3)?,
                    time: row.get(4)?,
                })
            },
        )
        .optional()
        .map_err(Into::into)
    }

    pub fn clear_messages(&self, project_id: i64) -> Result<(), DbError> {
        self.clear_messages_scoped(project_id, None)
    }

    pub fn clear_messages_scoped(
        &self,
        project_id: i64,
        scope: Option<&ClearConversationScope>,
    ) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let exists: bool = tx.query_row(
            "SELECT EXISTS (SELECT 1 FROM projects WHERE id = ?1)",
            [project_id],
            |row| row.get(0),
        )?;
        if !exists {
            return Err(DbError::ProjectNotFound(project_id));
        }
        let kind = scope.and_then(|s| s.kind.as_deref()).unwrap_or("all");
        match kind {
            "agent" | "copy" => {
                if let Some(agent) = scope.and_then(|s| s.agent.as_deref()) {
                    tx.execute(
                        "DELETE FROM messages WHERE project_id = ?1 AND channel_id IS NULL AND item_id IS NULL AND (\"from\" = ?2 OR \"to\" = ?2)",
                        params![project_id, agent],
                    )?;
                    tx.execute(
                        "DELETE FROM agent_sessions WHERE project_id = ?1 AND agent = ?2",
                        params![project_id, agent],
                    )?;
                    tx.execute(
                        "DELETE FROM agent_card_sessions WHERE project_id = ?1 AND agent = ?2",
                        params![project_id, agent],
                    )?;
                    tx.execute(
                        "DELETE FROM turn_work_steps WHERE project_id = ?1 AND agent = ?2",
                        params![project_id, agent],
                    )?;
                }
            }
            "general" => {
                tx.execute(
                    "DELETE FROM messages WHERE project_id = ?1 AND channel_id = ?2 AND item_id IS NULL",
                    params![project_id, GENERAL_CHANNEL_ID],
                )?;
            }
            "channel" => {
                if let Some(channel_id) = scope.and_then(|s| s.channel_id) {
                    tx.execute(
                        "DELETE FROM messages WHERE project_id = ?1 AND channel_id = ?2",
                        params![project_id, channel_id],
                    )?;
                }
            }
            "thread" => {
                if let Some(item_id) = scope.and_then(|s| s.item_id.as_deref()) {
                    tx.execute(
                        "DELETE FROM messages WHERE project_id = ?1 AND item_id = ?2",
                        params![project_id, item_id],
                    )?;
                    tx.execute(
                        "DELETE FROM turn_work_steps WHERE project_id = ?1 AND card_id = ?2",
                        params![project_id, item_id],
                    )?;
                }
            }
            "triage" => {
                if let Some(item_ids) = scope.map(|s| &s.item_ids) {
                    for item_id in item_ids {
                        tx.execute(
                            "DELETE FROM messages WHERE project_id = ?1 AND item_id = ?2",
                            params![project_id, item_id],
                        )?;
                        tx.execute(
                            "DELETE FROM turn_work_steps WHERE project_id = ?1 AND card_id = ?2",
                            params![project_id, item_id],
                        )?;
                    }
                }
            }
            _ => {
                tx.execute("DELETE FROM messages WHERE project_id = ?1", [project_id])?;
                tx.execute(
                    "DELETE FROM agent_sessions WHERE project_id = ?1",
                    [project_id],
                )?;
                tx.execute(
                    "DELETE FROM agent_card_sessions WHERE project_id = ?1",
                    [project_id],
                )?;
                tx.execute(
                    "DELETE FROM turn_work_steps WHERE project_id = ?1",
                    [project_id],
                )?;
            }
        }
        clear_answered_history(&tx, project_id, scope)?;
        tx.commit()?;
        Ok(())
    }

#[allow(clippy::too_many_arguments)] // cada argumento é uma coluna da mensagem
    pub fn insert_message(
        &self,
        project_id: i64,
        from: Speaker,
        to: Speaker,
        text: &str,
        time: u64,
        channel_id: Option<i64>,
        item_id: Option<&str>,
        activity: Option<&TurnActivity>,
        request_proposal: Option<&RequestProposal>,
        usage: Option<&TurnUsage>,
    ) -> Result<(), DbError> {
        let activity = activity
            .map(serde_json::to_string)
            .transpose()
            .map_err(|error| DbError::MessageActivityData(error.to_string()))?;
        let request_proposal = request_proposal
            .map(serde_json::to_string)
            .transpose()
            .map_err(|error| DbError::MessageProposalData(error.to_string()))?;
        let usage = usage
            .map(serde_json::to_string)
            .transpose()
            .map_err(|error| DbError::MessageActivityData(error.to_string()))?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let inserted = tx.execute(
            "INSERT INTO messages(project_id, from_agent, to_agent, text, created_at, channel_id, item_id, activity, request_proposal, usage) \
             SELECT id, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10 FROM projects WHERE id = ?1",
            params![
                project_id,
                from.as_str(),
                to.as_str(),
                text,
                time as i64,
                channel_id,
                item_id,
                activity,
                request_proposal,
                usage
            ],
        )?;
        if inserted == 0 {
            return Err(DbError::ProjectNotFound(project_id));
        }
        if let Some(card_id) = item_id {
            let row_id = tx.last_insert_rowid();
            tx.execute(
                "UPDATE search_messages_fts SET item_id = ?2 WHERE rowid = ?1",
                params![row_id, card_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn insert_task_result(
        &self,
        project_id: i64,
        from: Speaker,
        time: u64,
        channel_id: Option<i64>,
        item_id: Option<&str>,
        result: &StoredTaskResult,
    ) -> Result<(), DbError> {
        let json = serde_json::to_string(result)
            .map_err(|error| DbError::MessageActivityData(error.to_string()))?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let inserted = tx.execute(
            "INSERT INTO messages(project_id, from_agent, to_agent, text, created_at, channel_id, item_id, task_result) \
             SELECT id, ?2, ?3, '', ?4, ?5, ?6, ?7 FROM projects WHERE id = ?1",
            params![project_id, from.as_str(), Speaker::User.as_str(), time as i64, channel_id, item_id, json],
        )?;
        if inserted == 0 {
            return Err(DbError::ProjectNotFound(project_id));
        }
        if let Some(card_id) = item_id {
            let row_id = tx.last_insert_rowid();
            tx.execute(
                "UPDATE search_messages_fts SET item_id = ?2 WHERE rowid = ?1",
                params![row_id, card_id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    // Última fala de agente na thread: é o entregável que o usuário revisa no ponto de revisão da etapa.
    pub fn last_agent_reply(&self, project_id: i64, item_id: &str) -> Result<Option<String>, DbError> {
        let conn = self.conn()?;
        Ok(conn
            .query_row(
                "SELECT text FROM messages \
                 WHERE project_id = ?1 AND item_id = ?2 AND from_agent <> ?3 AND trim(text) <> '' \
                 ORDER BY id DESC LIMIT 1",
                params![project_id, item_id, Speaker::User.as_str()],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn load_history(&self, project_id: i64) -> Result<Vec<VokiaEvent>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare(
            "SELECT id, from_agent, to_agent, text, created_at, channel_id, activity, request_proposal, usage, task_result, item_id FROM ( \
                 SELECT id, from_agent, to_agent, text, created_at, channel_id, activity, request_proposal, usage, task_result, item_id FROM messages \
                 WHERE project_id = ?1 ORDER BY id DESC LIMIT ?2 \
             ) ORDER BY id",
        )?;
        let rows = statement.query_map(params![project_id, HISTORY_LIMIT], map_message_row)?;
        rows.map(|row| Ok(row_to_event(project_id, row?)?.event))
            .collect()
    }

    pub fn load_history_page(
        &self,
        project_id: i64,
        scope: &HistoryScope,
        before_id: Option<i64>,
        limit: usize,
    ) -> Result<HistoryPage, DbError> {
        let conn = self.read_conn()?;
        let effective_limit = limit.clamp(1, 200);
        let fetch_limit = (effective_limit + 1) as i64;
        let mut raw_rows: Vec<RawMessageRow> = match scope {
            HistoryScope::All => {
                let mut stmt = conn.prepare(
                    "SELECT id, from_agent, to_agent, text, created_at, channel_id, activity, request_proposal, usage, task_result, item_id \
                     FROM messages \
                     WHERE project_id = ?1 AND (?2 IS NULL OR id < ?2) \
                     ORDER BY id DESC LIMIT ?3",
                )?;
                let iter = stmt.query_map(params![project_id, before_id, fetch_limit], map_message_row)?;
                iter.collect::<rusqlite::Result<Vec<_>>>()?
            }
            HistoryScope::General => {
                let mut stmt = conn.prepare(
                    "SELECT id, from_agent, to_agent, text, created_at, channel_id, activity, request_proposal, usage, task_result, item_id \
                     FROM messages \
                     WHERE project_id = ?1 AND channel_id = ?2 AND item_id IS NULL AND (?3 IS NULL OR id < ?3) \
                     ORDER BY id DESC LIMIT ?4",
                )?;
                let iter = stmt.query_map(
                    params![project_id, GENERAL_CHANNEL_ID, before_id, fetch_limit],
                    map_message_row,
                )?;
                iter.collect::<rusqlite::Result<Vec<_>>>()?
            }
            HistoryScope::Channel(channel_id) => {
                let mut stmt = conn.prepare(
                    "SELECT id, from_agent, to_agent, text, created_at, channel_id, activity, request_proposal, usage, task_result, item_id \
                     FROM messages \
                     WHERE project_id = ?1 AND channel_id = ?2 AND (?3 IS NULL OR id < ?3) \
                     ORDER BY id DESC LIMIT ?4",
                )?;
                let iter = stmt.query_map(
                    params![project_id, channel_id, before_id, fetch_limit],
                    map_message_row,
                )?;
                iter.collect::<rusqlite::Result<Vec<_>>>()?
            }
            HistoryScope::Thread(item_id) => {
                let mut stmt = conn.prepare(
                    "SELECT id, from_agent, to_agent, text, created_at, channel_id, activity, request_proposal, usage, task_result, item_id \
                     FROM messages \
                     WHERE project_id = ?1 AND item_id = ?2 AND (?3 IS NULL OR id < ?3) \
                     ORDER BY id DESC LIMIT ?4",
                )?;
                let iter = stmt.query_map(
                    params![project_id, item_id, before_id, fetch_limit],
                    map_message_row,
                )?;
                iter.collect::<rusqlite::Result<Vec<_>>>()?
            }
            HistoryScope::Agent(agent) => {
                let mut stmt = conn.prepare(
                    "SELECT id, from_agent, to_agent, text, created_at, channel_id, activity, request_proposal, usage, task_result, item_id \
                     FROM messages \
                     WHERE project_id = ?1 AND channel_id IS NULL AND item_id IS NULL \
                       AND (from_agent = ?2 OR to_agent = ?2) \
                       AND (?3 IS NULL OR id < ?3) \
                     ORDER BY id DESC LIMIT ?4",
                )?;
                let iter = stmt.query_map(
                    params![project_id, agent, before_id, fetch_limit],
                    map_message_row,
                )?;
                iter.collect::<rusqlite::Result<Vec<_>>>()?
            }
        };

        let has_more = raw_rows.len() > effective_limit;
        if has_more {
            raw_rows.truncate(effective_limit);
        }
        raw_rows.reverse();

        let mut events = Vec::with_capacity(raw_rows.len());
        for raw in raw_rows {
            events.push(row_to_event(project_id, raw)?);
        }
        let next_before_id = if has_more {
            events.first().map(|entry| entry.id)
        } else {
            None
        };
        Ok(HistoryPage {
            events,
            has_more,
            next_before_id,
        })
    }

    pub fn load_thread_summaries(&self, project_id: i64) -> Result<Vec<ThreadSummary>, DbError> {
        let conn = self.read_conn()?;
        let mut summary_stmt = conn.prepare(
            "SELECT item_id, \
                    MAX(created_at) AS last_activity, \
                    COUNT(*) AS message_count, \
                    SUM(CASE WHEN task_result IS NULL AND from_agent <> ?2 AND to_agent <> ?2 THEN 1 ELSE 0 END) AS exchange_count \
             FROM messages \
             WHERE project_id = ?1 AND item_id IS NOT NULL AND item_id <> '' \
             GROUP BY item_id \
             ORDER BY last_activity DESC",
        )?;
        let mut summaries: Vec<ThreadSummary> = summary_stmt
            .query_map(params![project_id, Speaker::User.as_str()], |row| {
                Ok(ThreadSummary {
                    item_id: row.get(0)?,
                    last_activity: row.get::<_, i64>(1)?.max(0) as u64,
                    message_count: row.get::<_, i64>(2)?.max(0) as usize,
                    exchange_count: row.get::<_, i64>(3)?.max(0) as usize,
                    participants: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        if summaries.is_empty() {
            return Ok(summaries);
        }

        let mut participants_by_item: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::with_capacity(summaries.len());
        let mut part_stmt = conn.prepare(
            "SELECT DISTINCT item_id, from_agent, to_agent \
             FROM messages \
             WHERE project_id = ?1 AND item_id IS NOT NULL AND item_id <> ''",
        )?;
        let part_rows = part_stmt.query_map([project_id], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
            ))
        })?;
        let user = Speaker::User.as_str();
        for row in part_rows {
            let (item_id, from_agent, to_agent) = row?;
            let list = participants_by_item.entry(item_id).or_default();
            if from_agent != user && !from_agent.is_empty() && !list.contains(&from_agent) {
                list.push(from_agent);
            }
            if to_agent != user && !to_agent.is_empty() && !list.contains(&to_agent) {
                list.push(to_agent);
            }
        }

        for summary in &mut summaries {
            if let Some(participants) = participants_by_item.remove(&summary.item_id) {
                summary.participants = participants;
            }
        }

        Ok(summaries)
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ThreadSummary {
    pub item_id: String,
    pub last_activity: u64,
    pub message_count: usize,
    pub exchange_count: usize,
    pub participants: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryScope {
    All,
    General,
    Channel(i64),
    Thread(String),
    Agent(String),
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPageEntry {
    pub id: i64,
    #[serde(flatten)]
    pub event: VokiaEvent,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryPage {
    pub events: Vec<HistoryPageEntry>,
    pub has_more: bool,
    pub next_before_id: Option<i64>,
}

type RawMessageRow = (
    i64,
    String,
    String,
    String,
    i64,
    Option<i64>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
    Option<String>,
);

fn map_message_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<RawMessageRow> {
    Ok((
        row.get::<_, i64>(0)?,
        row.get::<_, String>(1)?,
        row.get::<_, String>(2)?,
        row.get::<_, String>(3)?,
        row.get::<_, i64>(4)?,
        row.get::<_, Option<i64>>(5)?,
        row.get::<_, Option<String>>(6)?,
        row.get::<_, Option<String>>(7)?,
        row.get::<_, Option<String>>(8)?,
        row.get::<_, Option<String>>(9)?,
        row.get::<_, Option<String>>(10)?,
    ))
}

fn row_to_event(project_id: i64, raw: RawMessageRow) -> Result<HistoryPageEntry, DbError> {
    let (id, from, to, text, time, channel_id, activity, request_proposal, usage, task_result, item_id) =
        raw;
    // Instâncias excluídas deixam remetentes que já não existem: o id bruto segue como Speaker::Foreign e a mensagem é carregada, marcada.
    let foreign_instance = Speaker::parse(&from).is_none() || Speaker::parse(&to).is_none();
    let from = Speaker::parse(&from).unwrap_or_else(|| Speaker::Foreign(from.clone()));
    let to = Speaker::parse(&to).unwrap_or_else(|| Speaker::Foreign(to.clone()));
    // JSON ilegível não derruba o histórico: a linha cai como mensagem vazia, como qualquer outra sem texto útil.
    if let Some(result) =
        task_result.and_then(|json| serde_json::from_str::<StoredTaskResult>(&json).ok())
    {
        return Ok(HistoryPageEntry {
            id,
            event: VokiaEvent::TaskResult {
                project_id,
                objective: result.objective,
                concluded: result.concluded,
                turns: result.turns,
                agents: result.agents,
                time: time as u64,
                channel_id,
                item_id,
            },
        });
    }
    let is_error = from != Speaker::User
        && (text == "Limite esgotado"
            || text.starts_with("A CLI ")
            || text.starts_with("Não foi possível iniciar a CLI ")
            || text.starts_with("Não foi possível executar a CLI ")
            || text.starts_with("Modelo ")
            || text.starts_with("A sessão da CLI ")
            || text.starts_with("Não foi possível preparar o MCP "));
    Ok(HistoryPageEntry {
        id,
        event: VokiaEvent::Message {
            from,
            to,
            foreign_instance,
            is_error,
            text,
            time: time as u64,
            project_id: Some(project_id),
            channel_id,
            item_id,
            // Atividade ilegível não pode esconder a mensagem: o histórico carrega sem ela.
            activity: activity.and_then(|json| serde_json::from_str(&json).ok()),
            request_proposal: request_proposal
                .and_then(|json| serde_json::from_str(&json).ok()),
            usage: usage.and_then(|json| serde_json::from_str(&json).ok()),
        },
    })
}

#[cfg(test)]
#[path = "../../tests/messages_tests.rs"]
mod tests;
