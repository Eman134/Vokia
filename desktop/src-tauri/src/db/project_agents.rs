use rusqlite::{params, OptionalExtension, Row};

use crate::agents::{Agent, AgentProfile};
use crate::orchestrator::fallback::LlmTarget;
use crate::providers::ModelTier;

use super::connection::Db;
use super::error::DbError;
use super::free_id::FreeId;
use super::orchestration::ensure_project;

const AGENT_COLUMNS: &str = "id, name, role, role_id, avatar, cli, model, model_tier, \
    reasoning_effort, follow_default_llm, fallback, command, builtin, extra_instructions, \
    title, description, chat_color, extra_dirs, notification_mode, backup_mode, economy_model";

// Ids de agente não aceitam hífen; o elenco geral ocupa o id mesmo sem registro no projeto, pela posição.
const AGENT_ID: FreeId = FreeId::joined(
    "SELECT EXISTS(SELECT 1 FROM project_agents WHERE project_id = ?1 AND id = ?2) \
         OR EXISTS(SELECT 1 FROM orch_placements WHERE project_id = ?1 AND agent_id = ?2)",
);

fn agent_from_row(row: &Row<'_>) -> rusqlite::Result<AgentProfile> {
    let id_raw: String = row.get(0)?;
    let id = Agent::from_stored(&id_raw).unwrap_or_else(Agent::argo);
    let model_tier_raw: Option<String> = row.get(7)?;
    let model_tier: Option<ModelTier> =
        model_tier_raw.and_then(|s| serde_json::from_str(&format!("\"{s}\"")).ok());
    let fallback_raw: String = row.get(10)?;
    let fallback: Vec<LlmTarget> = serde_json::from_str(&fallback_raw).unwrap_or_default();
    let extra_dirs_raw: String = row.get(17)?;
    let extra_dirs: Vec<String> = serde_json::from_str(&extra_dirs_raw).unwrap_or_default();
    let economy_model_raw: Option<String> = row.get(20)?;
    let economy_model: Option<LlmTarget> = economy_model_raw.and_then(|raw| serde_json::from_str(&raw).ok());
    let follow_int: i64 = row.get(9)?;
    let builtin_int: i64 = row.get(12)?;
    Ok(AgentProfile {
        id,
        name: row.get(1)?,
        role: row.get(2)?,
        role_id: row.get(3)?,
        avatar: row.get(4)?,
        cli: row.get(5)?,
        model: row.get(6)?,
        model_tier,
        reasoning_effort: row.get(8)?,
        follow_default_llm: follow_int != 0,
        fallback,
        economy_model,
        command: row.get(11)?,
        builtin: builtin_int != 0,
        extra_instructions: row.get(13)?,
        title: row.get(14)?,
        description: row.get(15)?,
        chat_color: row.get(16)?,
        extra_dirs,
        notification_mode: row.get(18)?,
        backup_mode: row.get(19)?,
    })
}

pub(in crate::db) fn unique_agent_id(
    conn: &rusqlite::Connection,
    project_id: i64,
    base: &str,
) -> Result<String, DbError> {
    AGENT_ID.next(conn, project_id, base)
}

pub(in crate::db) fn list_agent_rows(
    conn: &rusqlite::Connection,
    project_id: i64,
) -> Result<Vec<AgentProfile>, DbError> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT {AGENT_COLUMNS} FROM project_agents \
         WHERE project_id = ?1 ORDER BY builtin DESC, lower(name), id"
    ))?;
    let rows = stmt.query_map([project_id], agent_from_row)?;
    Ok(rows.collect::<Result<_, _>>()?)
}

pub(in crate::db) fn read_agent_row(
    conn: &rusqlite::Connection,
    project_id: i64,
    agent_id: &str,
) -> Result<Option<AgentProfile>, DbError> {
    Ok(conn
        .query_row(
            &format!("SELECT {AGENT_COLUMNS} FROM project_agents WHERE project_id = ?1 AND id = ?2"),
            params![project_id, agent_id],
            agent_from_row,
        )
        .optional()?)
}

fn tier_text(tier: ModelTier) -> Option<String> {
    serde_json::to_string(&tier).ok().map(|text| text.trim_matches('"').to_string())
}

pub(in crate::db) fn insert_or_update_agent_row(
    conn: &rusqlite::Connection,
    project_id: i64,
    profile: &AgentProfile,
) -> Result<(), DbError> {
    let model_tier = profile.model_tier.and_then(tier_text);
    let fallback_json = serde_json::to_string(&profile.fallback).unwrap_or_else(|_| "[]".into());
    let extra_dirs_json =
        serde_json::to_string(&profile.extra_dirs).unwrap_or_else(|_| "[]".into());
    let economy_model_json = profile.economy_model.as_ref().and_then(|target| serde_json::to_string(target).ok());
    conn.execute(
        "INSERT INTO project_agents (project_id, id, name, role, role_id, avatar, cli, model, \
            model_tier, reasoning_effort, follow_default_llm, fallback, command, builtin, \
            extra_instructions, title, description, chat_color, extra_dirs, notification_mode, backup_mode, \
            economy_model) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22) \
         ON CONFLICT (project_id, id) DO UPDATE SET \
            name = excluded.name, role = excluded.role, role_id = excluded.role_id, \
            avatar = excluded.avatar, cli = excluded.cli, model = excluded.model, \
            model_tier = excluded.model_tier, reasoning_effort = excluded.reasoning_effort, \
            follow_default_llm = excluded.follow_default_llm, fallback = excluded.fallback, \
            command = excluded.command, builtin = excluded.builtin, \
            extra_instructions = excluded.extra_instructions, title = excluded.title, \
            description = excluded.description, chat_color = excluded.chat_color, \
            extra_dirs = excluded.extra_dirs, notification_mode = excluded.notification_mode, \
            backup_mode = excluded.backup_mode, economy_model = excluded.economy_model, \
            updated_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)",
        params![
            project_id,
            profile.id.as_str(),
            profile.name,
            profile.role,
            profile.role_id,
            profile.avatar,
            profile.cli,
            profile.model,
            model_tier,
            profile.reasoning_effort,
            i64::from(profile.follow_default_llm),
            fallback_json,
            profile.command,
            i64::from(profile.builtin),
            profile.extra_instructions,
            profile.title,
            profile.description,
            profile.chat_color,
            extra_dirs_json,
            profile.notification_mode.as_deref().unwrap_or("default"),
            profile.backup_mode.as_deref().unwrap_or("global"),
            economy_model_json,
        ],
    )?;
    Ok(())
}

impl Db {
    pub fn list_project_agents(&self, project_id: i64) -> Result<Vec<AgentProfile>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        list_agent_rows(&conn, project_id)
    }

    pub fn read_project_agent(
        &self,
        project_id: i64,
        agent_id: &str,
    ) -> Result<Option<AgentProfile>, DbError> {
        read_agent_row(&*self.read_conn()?, project_id, agent_id)
    }

    pub fn backfill_project_agent_tiers(&self, tier: ModelTier) -> Result<(), DbError> {
        self.conn()?.execute(
            "UPDATE project_agents SET model_tier = ?1 WHERE follow_default_llm = 1 AND model_tier IS NULL",
            [tier_text(tier)],
        )?;
        Ok(())
    }

    pub fn seed_project_agents_if_empty(
        &self,
        project_id: i64,
        agents: &[AgentProfile],
    ) -> Result<usize, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let count: i64 = tx.query_row(
            "SELECT COUNT(1) FROM project_agents WHERE project_id = ?1",
            [project_id],
            |row| row.get(0),
        )?;
        if count > 0 {
            return Ok(0);
        }
        let mut inserted = 0;
        for profile in agents {
            insert_or_update_agent_row(&tx, project_id, profile)?;
            inserted += 1;
        }
        tx.commit()?;
        Ok(inserted)
    }
}
