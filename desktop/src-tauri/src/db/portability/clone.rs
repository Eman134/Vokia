use rusqlite::Connection;
use serde::Deserialize;

use crate::db::connection::Db;
use crate::db::error::DbError;
use crate::db::orchestration::{copy_missing_settings, read_snapshot_for_project};
use crate::db::project_agents::list_agent_rows;
use crate::db::project_roles::list_role_rows;

use super::export::{agent_bundle, flow_bundle, role_bundle};
use super::import::{BundleImporter, ImportResult, ImportStrategy};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CloneKind {
    Role,
    Agent,
    Flow,
    All,
}

impl CloneKind {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::Agent => "agent",
            Self::Flow => "flow",
            Self::All => "all",
        }
    }

    // Papel e agente pedidos um a um viram cópias; o que acompanha um fluxo aproveita o que já existe no projeto.
    const fn strategy(self) -> ImportStrategy {
        match self {
            Self::Role | Self::Agent => ImportStrategy::Clone,
            Self::Flow | Self::All => ImportStrategy::Reuse,
        }
    }
}

struct ProjectCloner<'a> {
    source: i64,
    importer: BundleImporter<'a>,
}

impl ProjectCloner<'_> {
    fn roles(&mut self, ids: &[String]) -> Result<(), DbError> {
        ids.iter().try_for_each(|id| self.importer.import(&role_bundle(self.importer.conn, self.source, id)?))
    }

    fn agents(&mut self, ids: &[String]) -> Result<(), DbError> {
        ids.iter().try_for_each(|id| self.importer.import(&agent_bundle(self.importer.conn, self.source, id)?))
    }

    fn flows(&mut self, ids: &[String]) -> Result<(), DbError> {
        ids.iter().try_for_each(|id| self.importer.import(&flow_bundle(self.importer.conn, self.source, id)?))
    }

    fn everything(&mut self) -> Result<(), DbError> {
        let conn: &Connection = self.importer.conn;
        let roles: Vec<String> = list_role_rows(conn, self.source)?.into_iter().map(|role| role.id).collect();
        let agents: Vec<String> =
            list_agent_rows(conn, self.source)?.into_iter().map(|agent| agent.id.as_str().to_string()).collect();
        let flows: Vec<String> =
            read_snapshot_for_project(conn, self.source)?.teams.into_iter().map(|flow| flow.id).collect();
        self.roles(&roles)?;
        self.agents(&agents)?;
        self.flows(&flows)
    }
}

impl Db {
    // Uma transação só: falha no meio não deixa metade do elenco no projeto de destino.
    pub fn clone_from_project(
        &self,
        source_project_id: i64,
        target_project_id: i64,
        kind: CloneKind,
        ids: &[String],
    ) -> Result<ImportResult, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let importer = BundleImporter::new(&tx, target_project_id, kind.strategy(), kind.as_str())?;
        copy_missing_settings(&tx, source_project_id, target_project_id)?;
        let mut cloner = ProjectCloner { source: source_project_id, importer };
        match kind {
            CloneKind::Role => cloner.roles(ids)?,
            CloneKind::Agent => cloner.agents(ids)?,
            CloneKind::Flow => cloner.flows(ids)?,
            CloneKind::All => cloner.everything()?,
        }
        let result = cloner.importer.result;
        tx.commit()?;
        Ok(result)
    }
}
