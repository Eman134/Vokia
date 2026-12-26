use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};

use crate::db::connection::Db;
use crate::db::error::DbError;
use crate::db::orchestration::ensure_project;
use crate::db::project_roles::{role_exists, unique_role_id};

use super::agent_import::AgentImport;
use super::bundle::{Bundle, BundleContent};
use super::model::{PortableAgent, PortableRole};

// O que fazer com um item cujo id já existe no projeto.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ImportStrategy {
    Reuse,
    Overwrite,
    Clone,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub kind: String,
    pub imported_flows: Vec<String>,
    pub imported_agents: Vec<String>,
    // Ids que o pacote usa no projeto: o elenco global precisa conhecê-los.
    #[serde(skip)]
    pub agent_ids: Vec<String>,
    pub imported_roles: Vec<String>,
}

impl ImportResult {
    pub(super) fn new(kind: &str) -> Self {
        Self { kind: kind.to_string(), ..Self::default() }
    }
}

// Grava pacotes num projeto, sempre dentro da transação de quem chamou.
pub(super) struct BundleImporter<'a> {
    pub(super) conn: &'a Connection,
    pub(super) project_id: i64,
    pub(super) strategy: ImportStrategy,
    pub(super) result: ImportResult,
}

impl<'a> BundleImporter<'a> {
    pub(super) fn new(
        conn: &'a Connection,
        project_id: i64,
        strategy: ImportStrategy,
        kind: &str,
    ) -> Result<Self, DbError> {
        ensure_project(conn, project_id)?;
        Ok(Self { conn, project_id, strategy, result: ImportResult::new(kind) })
    }

    pub(super) fn import(&mut self, bundle: &Bundle) -> Result<(), DbError> {
        match &bundle.content {
            BundleContent::Role(role) => {
                self.import_role(role)?;
            }
            BundleContent::Agent(agent) => {
                let role_id = agent.embedded_role.as_ref().map(|role| self.import_role(role)).transpose()?;
                self.import_agent(agent, role_id, false)?;
            }
            BundleContent::Flow(flow) => self.import_flow(flow)?,
        }
        Ok(())
    }

    // Devolve o id que o papel tem no projeto.
    pub(super) fn import_role(&mut self, role: &PortableRole) -> Result<String, DbError> {
        let base = role.id();
        let target = match self.strategy {
            ImportStrategy::Overwrite => base,
            ImportStrategy::Reuse if role_exists(self.conn, self.project_id, &base)? => return Ok(base),
            ImportStrategy::Reuse => base,
            ImportStrategy::Clone => unique_role_id(self.conn, self.project_id, &base)?,
        };
        self.conn.execute(
            "INSERT INTO project_roles (project_id, id, name, description, instructions) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (project_id, id) DO UPDATE SET \
               name = excluded.name, description = excluded.description, \
               instructions = excluded.instructions, \
               updated_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)",
            params![self.project_id, target, role.name, role.description, role.instructions],
        )?;
        self.result.imported_roles.push(role.name.clone());
        Ok(target)
    }

    pub(super) fn import_agent(
        &mut self,
        agent: &PortableAgent,
        role_id: Option<String>,
        joins_flow: bool,
    ) -> Result<String, DbError> {
        let import = AgentImport { project_id: self.project_id, strategy: self.strategy, joins_flow };
        let (id, written) = import.run(self.conn, agent, role_id)?;
        if written {
            self.result.imported_agents.push(agent.name.clone());
        }
        self.result.agent_ids.push(id.clone());
        Ok(id)
    }
}

impl Db {
    pub fn apply_import_bundle(
        &self,
        target_project_id: i64,
        raw_json: &str,
        strategy: ImportStrategy,
    ) -> Result<ImportResult, DbError> {
        let bundle = Bundle::parse(raw_json)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let mut importer = BundleImporter::new(&tx, target_project_id, strategy, bundle.kind())?;
        importer.import(&bundle)?;
        let result = importer.result;
        tx.commit()?;
        Ok(result)
    }
}
