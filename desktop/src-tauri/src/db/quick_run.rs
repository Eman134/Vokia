use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::connection::Db;
use super::error::DbError;

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as i64
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickRunRecord {
    pub id: String,
    pub project_id: i64,
    pub prompt: String,
    pub agent: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub worktree_path: Option<String>,
    pub branch: Option<String>,
    pub base_ref: Option<String>,
    pub status: String,
    pub promoted_card_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardUsageSummary {
    pub input_tokens: i64,
    pub output_tokens: i64,
    pub cached_input_tokens: i64,
    pub cost_usd: f64,
    pub duration_ms: i64,
    pub turns: i64,
    pub budget_usd: Option<f64>,
    pub preferred_provider: Option<String>,
    pub preferred_model: Option<String>,
}

#[derive(Clone, Debug)]
pub struct NewQuickRun {
    pub id: String,
    pub project_id: i64,
    pub prompt: String,
    pub agent: String,
    pub provider_id: Option<String>,
    pub model: Option<String>,
    pub worktree_path: Option<String>,
    pub branch: Option<String>,
    pub base_ref: Option<String>,
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<QuickRunRecord> {
    Ok(QuickRunRecord {
        id: row.get(0)?,
        project_id: row.get(1)?,
        prompt: row.get(2)?,
        agent: row.get(3)?,
        provider_id: row.get(4)?,
        model: row.get(5)?,
        worktree_path: row.get(6)?,
        branch: row.get(7)?,
        base_ref: row.get(8)?,
        status: row.get(9)?,
        promoted_card_id: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

impl Db {
    pub fn insert_quick_run(&self, input: &NewQuickRun) -> Result<QuickRunRecord, DbError> {
        let now = now_millis();
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO quick_runs (
                id, project_id, prompt, agent, provider_id, model,
                worktree_path, branch, base_ref, status, promoted_card_id,
                created_at, updated_at
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 'running', NULL, ?10, ?10)",
            params![
                input.id,
                input.project_id,
                input.prompt,
                input.agent,
                input.provider_id,
                input.model,
                input.worktree_path,
                input.branch,
                input.base_ref,
                now,
            ],
        )?;
        Ok(QuickRunRecord {
            id: input.id.clone(),
            project_id: input.project_id,
            prompt: input.prompt.clone(),
            agent: input.agent.clone(),
            provider_id: input.provider_id.clone(),
            model: input.model.clone(),
            worktree_path: input.worktree_path.clone(),
            branch: input.branch.clone(),
            base_ref: input.base_ref.clone(),
            status: "running".to_string(),
            promoted_card_id: None,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn get_quick_run(
        &self,
        project_id: i64,
        id: &str,
    ) -> Result<Option<QuickRunRecord>, DbError> {
        let conn = self.conn()?;
        conn.query_row(
            "SELECT id, project_id, prompt, agent, provider_id, model,
                    worktree_path, branch, base_ref, status, promoted_card_id,
                    created_at, updated_at
             FROM quick_runs WHERE project_id = ?1 AND id = ?2",
            params![project_id, id],
            map_row,
        )
        .optional()
        .map_err(DbError::from)
    }

    pub fn list_quick_runs(&self, project_id: i64) -> Result<Vec<QuickRunRecord>, DbError> {
        let conn = self.conn()?;
        let mut stmt = conn.prepare(
            "SELECT id, project_id, prompt, agent, provider_id, model,
                    worktree_path, branch, base_ref, status, promoted_card_id,
                    created_at, updated_at
             FROM quick_runs
             WHERE project_id = ?1 AND status != 'discarded'
             ORDER BY updated_at DESC
             LIMIT 30",
        )?;
        let rows = stmt.query_map([project_id], map_row)?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn update_quick_run_status(
        &self,
        project_id: i64,
        id: &str,
        status: &str,
    ) -> Result<(), DbError> {
        let now = now_millis();
        let conn = self.conn()?;
        conn.execute(
            "UPDATE quick_runs SET status = ?1, updated_at = ?2 WHERE project_id = ?3 AND id = ?4",
            params![status, now, project_id, id],
        )?;
        Ok(())
    }

    pub fn mark_quick_run_promoted(
        &self,
        project_id: i64,
        id: &str,
        card_id: &str,
    ) -> Result<(), DbError> {
        let now = now_millis();
        let conn = self.conn()?;
        conn.execute(
            "UPDATE quick_runs
             SET status = 'promoted', promoted_card_id = ?1, updated_at = ?2
             WHERE project_id = ?3 AND id = ?4",
            params![card_id, now, project_id, id],
        )?;
        Ok(())
    }

    pub fn get_card_usage_summary(
        &self,
        project_id: i64,
        item_id: &str,
    ) -> Result<CardUsageSummary, DbError> {
        let stage_prefix = format!("{item_id}.%");
        let conn = self.conn()?;
        let (input_tokens, output_tokens, cached_input_tokens, cost_usd, duration_ms, turns): (
            i64,
            i64,
            i64,
            f64,
            i64,
            i64,
        ) = conn.query_row(
            "SELECT
                COALESCE(SUM(input_tokens), 0),
                COALESCE(SUM(output_tokens), 0),
                COALESCE(SUM(cached_input_tokens), 0),
                COALESCE(SUM(cost_usd_estimated), 0.0),
                COALESCE(SUM(duration_ms), 0),
                COUNT(*)
             FROM usage_records
             WHERE project_id = ?1 AND (card_id = ?2 OR card_id LIKE ?3)",
            params![project_id, item_id, stage_prefix],
            |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                    row.get(5)?,
                ))
            },
        )?;
        let (budget_usd, preferred_provider, preferred_model): (
            Option<f64>,
            Option<String>,
            Option<String>,
        ) = conn
            .query_row(
                "SELECT budget_usd, preferred_provider, preferred_model
                 FROM backlog_items WHERE project_id = ?1 AND id = ?2",
                params![project_id, item_id],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .optional()?
            .unwrap_or((None, None, None));
        Ok(CardUsageSummary {
            input_tokens,
            output_tokens,
            cached_input_tokens,
            cost_usd,
            duration_ms,
            turns,
            budget_usd,
            preferred_provider,
            preferred_model,
        })
    }

    pub fn set_card_budget_and_model(
        &self,
        project_id: i64,
        item_id: &str,
        budget_usd: Option<f64>,
        preferred_provider: Option<&str>,
        preferred_model: Option<&str>,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE backlog_items
             SET budget_usd = ?3, preferred_provider = ?4, preferred_model = ?5
             WHERE project_id = ?1 AND id = ?2",
            params![
                project_id,
                item_id,
                budget_usd,
                preferred_provider,
                preferred_model,
            ],
        )?;
        Ok(())
    }
}
