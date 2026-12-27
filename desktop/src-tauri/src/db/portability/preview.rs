use std::collections::HashSet;

use rusqlite::Connection;
use serde::Serialize;

use crate::db::connection::Db;
use crate::db::error::DbError;
use crate::db::orchestration::{ensure_project, read_snapshot_for_project};
use crate::db::project_agents::list_agent_rows;
use crate::db::project_roles::list_role_rows;

use super::bundle::{Bundle, BundleContent};
use super::model::{PortableAgent, PortableFlow, PortableRole};

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub kind: String,
    pub schema: String,
    pub flows: Vec<String>,
    pub agents: Vec<String>,
    pub roles: Vec<String>,
    pub conflicts: Vec<String>,
}

struct PreviewBuilder {
    preview: ImportPreview,
    roles: HashSet<String>,
    agents: HashSet<String>,
    flows: HashSet<String>,
}

impl PreviewBuilder {
    fn new(conn: &Connection, project_id: i64, bundle: &Bundle) -> Result<Self, DbError> {
        ensure_project(conn, project_id)?;
        let agents = list_agent_rows(conn, project_id)?;
        let flows = read_snapshot_for_project(conn, project_id)?.teams;
        Ok(Self {
            preview: ImportPreview {
                kind: bundle.kind().to_string(),
                schema: bundle.schema.to_string(),
                flows: Vec::new(),
                agents: Vec::new(),
                roles: Vec::new(),
                conflicts: Vec::new(),
            },
            roles: list_role_rows(conn, project_id)?.into_iter().map(|role| role.id).collect(),
            agents: agents.into_iter().map(|agent| agent.id.as_str().to_string()).collect(),
            flows: flows.into_iter().map(|flow| flow.id).collect(),
        })
    }

    fn role(&mut self, role: &PortableRole) {
        self.preview.roles.push(role.name.clone());
        if self.roles.contains(&role.id()) {
            self.preview.conflicts.push(format!("Role: {}", role.name));
        }
    }

    fn agent(&mut self, agent: &PortableAgent) {
        self.preview.agents.push(agent.name.clone());
        if self.agents.contains(&agent.id()) {
            self.preview.conflicts.push(format!("Agent: {}", agent.name));
        }
    }

    fn flow(&mut self, flow: &PortableFlow) {
        self.preview.flows.push(flow.name.clone());
        if self.flows.contains(&flow.id()) {
            self.preview.conflicts.push(format!("Flow: {}", flow.name));
        }
        flow.agents.iter().for_each(|agent| self.agent(agent));
        flow.roles.iter().for_each(|role| self.role(role));
    }
}

impl Db {
    pub fn preview_import_bundle(&self, target_project_id: i64, raw_json: &str) -> Result<ImportPreview, DbError> {
        let bundle = Bundle::parse(raw_json)?;
        let mut builder = PreviewBuilder::new(&*self.read_conn()?, target_project_id, &bundle)?;
        match &bundle.content {
            BundleContent::Role(role) => builder.role(role),
            BundleContent::Agent(agent) => {
                builder.agent(agent);
                agent.embedded_role.iter().for_each(|role| builder.role(role));
            }
            BundleContent::Flow(flow) => builder.flow(flow),
        }
        Ok(builder.preview)
    }
}
