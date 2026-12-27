use std::collections::HashMap;

use rusqlite::{params, Connection};
use serde::Serialize;

use crate::events::Speaker;

use super::connection::Db;
use super::error::DbError;

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThreadSummary {
    pub item_id: String,
    pub last_activity: u64,
    pub message_count: usize,
    pub exchange_count: usize,
    pub participants: Vec<String>,
    pub usage: Vec<ThreadAgentUsage>,
}

// `last_at` é o turno mais novo já somado: quem recebe só acrescenta mensagens posteriores a ele.
#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ThreadAgentUsage {
    pub agent: String,
    pub cost_usd: f64,
    pub work_ms: i64,
    pub turns: i64,
    pub last_at: i64,
}

// Mensagens antigas não têm durationMs; o tempo delas é o de pensamento mais o das ferramentas.
const USAGE_BY_ITEM_SQL: &str = "
    SELECT item_id, from_agent, SUM(cost), SUM(work), COUNT(*), MAX(created_at) FROM (
        SELECT item_id, from_agent, created_at,
               MAX(COALESCE(json_extract(usage, '$.costUsd'), 0.0), 0.0) AS cost,
               MAX(COALESCE(json_extract(usage, '$.durationMs'), 0),
                   COALESCE(json_extract(activity, '$.thinkingMs'), 0)
                   + COALESCE((SELECT SUM(json_extract(tool.value, '$.durationMs'))
                               FROM json_each(activity, '$.tools') AS tool), 0)) AS work
        FROM messages
        WHERE project_id = ?1 AND item_id IS NOT NULL AND item_id <> ''
          AND (usage IS NOT NULL OR activity IS NOT NULL)
    )
    WHERE cost > 0 OR work > 0
    GROUP BY item_id, from_agent";

fn usage_by_item(conn: &Connection, project_id: i64) -> Result<HashMap<String, Vec<ThreadAgentUsage>>, DbError> {
    let mut statement = conn.prepare_cached(USAGE_BY_ITEM_SQL)?;
    let rows = statement.query_map([project_id], |row| {
        Ok((
            row.get::<_, String>(0)?,
            ThreadAgentUsage {
                agent: row.get(1)?,
                cost_usd: row.get(2)?,
                work_ms: row.get(3)?,
                turns: row.get(4)?,
                last_at: row.get(5)?,
            },
        ))
    })?;
    let mut by_item: HashMap<String, Vec<ThreadAgentUsage>> = HashMap::new();
    for row in rows {
        let (item_id, usage) = row?;
        by_item.entry(item_id).or_default().push(usage);
    }
    Ok(by_item)
}

impl Db {
    pub fn load_thread_summaries(&self, project_id: i64) -> Result<Vec<ThreadSummary>, DbError> {
        let conn = self.read_conn()?;
        let mut summary_stmt = conn.prepare_cached(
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
                    usage: Vec::new(),
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;

        if summaries.is_empty() {
            return Ok(summaries);
        }

        let mut participants_by_item: HashMap<String, Vec<String>> =
            HashMap::with_capacity(summaries.len());
        let mut part_stmt = conn.prepare_cached(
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

        let mut usage_by_item = usage_by_item(&conn, project_id)?;
        for summary in &mut summaries {
            summary.usage = usage_by_item.remove(&summary.item_id).unwrap_or_default();
            if let Some(participants) = participants_by_item.remove(&summary.item_id) {
                summary.participants = participants;
            }
        }

        Ok(summaries)
    }
}
