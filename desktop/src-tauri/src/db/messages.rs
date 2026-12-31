use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::claude::{TurnActivity, TurnUsage};
use crate::events::{Agent, RequestProposal, Speaker, VokiaEvent};

use super::task_card_updates::clear_old_updates;
use super::answered_history::clear_answered_history;
use super::connection::Db;
use super::error::DbError;

const HISTORY_LIMIT: i64 = 500;
const LIMIT_TEXT: &str = "Limite esgotado";
const ERROR_PREFIXES: [&str; 6] = [
    "A CLI ",
    "Não foi possível iniciar a CLI ",
    "Não foi possível executar a CLI ",
    "Modelo ",
    "A sessão da CLI ",
    "Não foi possível preparar o MCP ",
];

pub struct MessageText {
    pub from: Speaker,
    pub to: Speaker,
    pub text: String,
    pub channel_id: Option<i64>,
    pub item_id: Option<String>,
}
// O #geral é o canal 0; channel_id nulo só existe em mensagem de card ou gravada antes do canal obrigatório.
pub const GENERAL_CHANNEL_ID: i64 = 0;

/// Não existe conversa individual: sem canal nem card, a mensagem pertence ao #geral.
pub fn anchored_channel(channel_id: Option<i64>, item_id: Option<&str>) -> Option<i64> {
    channel_id.or_else(|| item_id.is_none().then_some(GENERAL_CHANNEL_ID))
}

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
        let conn = self.read_conn()?;
        if let Some(msg_id) = id {
            return conn
                .query_row(
                    "SELECT id, from_agent, to_agent, text, created_at FROM messages WHERE project_id = ?1 AND id = ?2 LIMIT 1",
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
            "SELECT id, from_agent, to_agent, text, created_at FROM messages WHERE project_id = ?1 AND created_at = ?2 ORDER BY id DESC LIMIT 1",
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

    pub fn last_card_reply(&self, project_id: i64, item_id: &str) -> Result<Option<String>, DbError> {
        Ok(self
            .conn()?
            .query_row(
                "SELECT text FROM messages WHERE project_id = ?1 AND item_id = ?2 AND from_agent <> 'user' \
                 AND to_agent = 'user' AND trim(text) <> '' ORDER BY id DESC LIMIT 1",
                params![project_id, item_id],
                |row| row.get(0),
            )
            .optional()?)
    }

    pub fn last_card_reply_by_agent(
        &self,
        project_id: i64,
        item_id: &str,
        agent_base: &str,
    ) -> Result<Option<String>, DbError> {
        let replica_pattern = format!("{agent_base}#%");
        Ok(self
            .conn()?
            .query_row(
                "SELECT text FROM messages WHERE project_id = ?1 AND item_id = ?2 \
                 AND (from_agent = ?3 OR from_agent LIKE ?4) \
                 AND to_agent = 'user' AND trim(text) <> '' ORDER BY id DESC LIMIT 1",
                params![project_id, item_id, agent_base, replica_pattern],
                |row| row.get(0),
            )
            .optional()?)
    }

    #[cfg_attr(not(test), allow(dead_code))]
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
                    clear_old_updates(&tx, project_id, Some(item_id))?;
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
                clear_old_updates(&tx, project_id, None)?;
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
        let channel_id = anchored_channel(channel_id, item_id);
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
        let channel_id = anchored_channel(channel_id, item_id);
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
        let conn = self.read_conn()?;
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

    // Mesma janela e mesmos filtros de `load_history`, só com o que o repasse usa: atividade e uso ficam no banco.
    pub fn recent_texts(&self, project_id: i64) -> Result<Vec<MessageText>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(
            "SELECT from_agent, to_agent, text, channel_id, item_id, task_result FROM ( \
                 SELECT id, from_agent, to_agent, text, channel_id, item_id, task_result FROM messages \
                 WHERE project_id = ?1 ORDER BY id DESC LIMIT ?2 \
             ) ORDER BY id",
        )?;
        let rows = statement.query_map(params![project_id, HISTORY_LIMIT], |row| {
            let from: String = row.get(0)?;
            let to: String = row.get(1)?;
            let task_result: Option<String> = row.get(5)?;
            let message = MessageText {
                from: Speaker::parse(&from).unwrap_or(Speaker::Foreign(from)),
                to: Speaker::parse(&to).unwrap_or(Speaker::Foreign(to)),
                text: row.get(2)?,
                channel_id: row.get(3)?,
                item_id: row.get(4)?,
            };
            Ok((message, stored_task_result(task_result).is_some()))
        })?;
        let mut messages = Vec::new();
        for row in rows {
            let (message, is_task_result) = row?;
            if !is_task_result && !is_error_text(&message.from, &message.text) {
                messages.push(message);
            }
        }
        Ok(messages)
    }

    pub fn load_history(&self, project_id: i64) -> Result<Vec<VokiaEvent>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(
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
                let mut stmt = conn.prepare_cached(
                    "SELECT id, from_agent, to_agent, text, created_at, channel_id, activity, request_proposal, usage, task_result, item_id \
                     FROM messages \
                     WHERE project_id = ?1 AND (?2 IS NULL OR id < ?2) \
                     ORDER BY id DESC LIMIT ?3",
                )?;
                let iter = stmt.query_map(params![project_id, before_id, fetch_limit], map_message_row)?;
                iter.collect::<rusqlite::Result<Vec<_>>>()?
            }
            HistoryScope::General => {
                let mut stmt = conn.prepare_cached(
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
                let mut stmt = conn.prepare_cached(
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
                let mut stmt = conn.prepare_cached(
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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryScope {
    All,
    General,
    Channel(i64),
    Thread(String),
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

fn stored_task_result(json: Option<String>) -> Option<StoredTaskResult> {
    serde_json::from_str(&json?).ok()
}

fn is_error_text(from: &Speaker, text: &str) -> bool {
    *from != Speaker::User && (text == LIMIT_TEXT || ERROR_PREFIXES.iter().any(|prefix| text.starts_with(prefix)))
}

fn row_to_event(project_id: i64, raw: RawMessageRow) -> Result<HistoryPageEntry, DbError> {
    let (id, from, to, text, time, channel_id, activity, request_proposal, usage, task_result, item_id) =
        raw;
    // Instâncias excluídas deixam remetentes que já não existem: o id bruto segue como Speaker::Foreign e a mensagem é carregada, marcada.
    let foreign_instance = Speaker::parse(&from).is_none() || Speaker::parse(&to).is_none();
    let from = Speaker::parse(&from).unwrap_or_else(|| Speaker::Foreign(from.clone()));
    let to = Speaker::parse(&to).unwrap_or_else(|| Speaker::Foreign(to.clone()));
    // JSON ilegível não derruba o histórico: a linha cai como mensagem vazia, como qualquer outra sem texto útil.
    if let Some(result) = stored_task_result(task_result) {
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
    let is_error = is_error_text(&from, &text);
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
