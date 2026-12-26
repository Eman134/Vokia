use serde::Serialize;

use crate::db::connection::Db;
use crate::db::error::DbError;
use crate::db::orchestration::Team;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FlowCatalogItem {
    pub id: String,
    pub name: String,
    pub leader_agent: Option<String>,
    pub agent_count: usize,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentCatalogItem {
    pub id: String,
    pub name: String,
    pub role: String,
    pub role_id: Option<String>,
    pub avatar: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleCatalogItem {
    pub id: String,
    pub name: String,
    pub description: String,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCatalogSummary {
    pub project_id: i64,
    pub project_name: String,
    pub project_color: Option<String>,
    pub project_symbol: String,
    pub flows: Vec<FlowCatalogItem>,
    pub agents: Vec<AgentCatalogItem>,
    pub roles: Vec<RoleCatalogItem>,
}

impl Db {
    pub fn list_projects_catalog_summary(&self) -> Result<Vec<ProjectCatalogSummary>, DbError> {
        let projects = self.list_projects()?;
        let mut out = Vec::with_capacity(projects.len());
        for project in projects {
            let snap = self.orchestration_for_project(project.id)?;
            let agents = self.list_project_agents(project.id).unwrap_or_default();
            let roles = self.list_project_roles(project.id).unwrap_or_default();
            let flows = snap
                .teams
                .iter()
                .map(|t: &Team| FlowCatalogItem {
                    id: t.id.clone(),
                    name: t.name.clone(),
                    leader_agent: t.leader_agent.clone(),
                    agent_count: snap.placements.iter().filter(|p| p.team_id == t.id).count(),
                })
                .collect();
            let agent_items = agents
                .into_iter()
                .filter(|a| !a.id.is_outside_map())
                .map(|a| AgentCatalogItem {
                    id: a.id.as_str().to_string(),
                    name: a.name,
                    role: a.role,
                    role_id: a.role_id,
                    avatar: a.avatar,
                })
                .collect();
            let role_items = roles
                .into_iter()
                .map(|r| RoleCatalogItem {
                    id: r.id,
                    name: r.name,
                    description: r.description,
                })
                .collect();
            out.push(ProjectCatalogSummary {
                project_id: project.id,
                project_name: project.name,
                project_color: project.color,
                project_symbol: project.symbol,
                flows,
                agents: agent_items,
                roles: role_items,
            });
        }
        Ok(out)
    }
}
