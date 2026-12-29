use rusqlite::{params, Connection};

use crate::agents::{canonical_agent_id, Agent, AgentProfile};

use crate::providers::ModelTier;

use crate::db::error::DbError;
use crate::db::project_agents::{insert_or_update_agent_row, unique_agent_id};

use super::import::ImportStrategy;
use super::model::PortableAgent;

const FALLBACK_AGENT_ID: &str = "agente";

// Id de agente aceita só letras minúsculas e dígitos, sem os hifens de um slug.
pub(super) fn portable_agent_id(slug: &str, name: &str) -> String {
    let source = if slug.is_empty() { name } else { slug };
    let id: String = canonical_agent_id(source).chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect();
    if id.is_empty() { FALLBACK_AGENT_ID.to_string() } else { id }
}

pub(super) struct AgentImport {
    pub project_id: i64,
    pub strategy: ImportStrategy,
    // Um agente ocupa um só fluxo: num pacote de fluxo, o já posicionado ganha uma cópia em vez de ser movido.
    pub joins_flow: bool,
}

impl AgentImport {
    // Devolve o id usado no projeto e se algo foi gravado.
    pub(super) fn run(&self, conn: &Connection, agent: &PortableAgent, role_id: Option<String>) -> Result<(String, bool), DbError> {
        let base = agent.id();
        // O elenco geral pode estar posicionado sem ter registro no projeto: a posição é o que conta.
        let taken = self.joins_flow && self.strategy != ImportStrategy::Overwrite && self.is_placed(conn, &base)?;
        let target = if self.strategy == ImportStrategy::Overwrite || !(taken || self.exists(conn, &base)?) {
            base.clone()
        } else if self.strategy == ImportStrategy::Reuse && !taken {
            return Ok((base, false));
        } else {
            unique_agent_id(conn, self.project_id, &base)?
        };
        self.insert(conn, agent, &base, &target, role_id)?;
        Ok((target, true))
    }

    fn exists(&self, conn: &Connection, id: &str) -> Result<bool, DbError> {
        Ok(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM project_agents WHERE project_id = ?1 AND id = ?2)",
            params![self.project_id, id],
            |row| row.get(0),
        )?)
    }

    fn is_placed(&self, conn: &Connection, id: &str) -> Result<bool, DbError> {
        Ok(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM orch_placements WHERE project_id = ?1 AND agent_id = ?2)",
            params![self.project_id, id],
            |row| row.get(0),
        )?)
    }

    fn insert(&self, conn: &Connection, agent: &PortableAgent, base: &str, target: &str, role_id: Option<String>) -> Result<(), DbError> {
        let id = Agent::from_stored(target).ok_or_else(|| DbError::InvalidAgent(target.to_string()))?;
        // Nomes precisam ser únicos: a cópia leva o mesmo número do id.
        let name = match target.strip_prefix(base).filter(|suffix| !suffix.is_empty()) {
            Some(suffix) => format!("{} {suffix}", agent.name),
            None => agent.name.clone(),
        };
        let or_default = |value: &str, fallback: &str| if value.is_empty() { fallback.to_string() } else { value.to_string() };
        let profile = AgentProfile {
            id,
            name,
            role: or_default(&agent.role, "Agent"),
            role_id: role_id.or_else(|| agent.role_slug.clone()),
            avatar: or_default(&agent.avatar, "droplet"),
            cli: agent.cli.clone(),
            model: agent.model.clone(),
            model_tier: agent.model_tier.or_else(|| agent.follow_default_llm.then(ModelTier::default)),
            reasoning_effort: agent.reasoning_effort.clone(),
            follow_default_llm: agent.follow_default_llm,
            fallback: agent.fallback.clone(),
            economy_model: agent.economy_model.clone(),
            command: String::new(),
            builtin: false,
            extra_instructions: agent.extra_instructions.clone(),
            title: agent.title.clone(),
            description: agent.description.clone(),
            chat_color: agent.chat_color.clone(),
            extra_dirs: agent.extra_dirs.clone(),
            notification_mode: agent.notification_mode.clone(),
            backup_mode: agent.backup_mode.clone(),
        };
        insert_or_update_agent_row(conn, self.project_id, &profile)
    }
}
