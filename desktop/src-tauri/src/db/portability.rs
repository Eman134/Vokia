use rusqlite::params;
use serde::{Deserialize, Serialize};

use crate::agents::{canonical_agent_id, Agent, AgentProfile};
use crate::orchestrator::fallback::LlmTarget;
use crate::providers::ModelTier;
use crate::roles::Role;

use super::connection::Db;
use super::error::DbError;
use super::orchestration::{ensure_project, read_snapshot_for_project, FlowEdge, FlowGateway, Layer, Placement, Team};
use super::project_agents::{insert_or_update_agent_row, unique_agent_id};
use super::project_roles::{role_slug, unique_role_id};

const FALLBACK_AGENT_ID: &str = "agente";

pub const SCHEMA_ROLE_V1: &str = "vokia/role@1";
pub const SCHEMA_AGENT_V1: &str = "vokia/agent@1";
pub const SCHEMA_FLOW_V1: &str = "vokia/flow@1";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BundleEnvelope<T> {
    pub schema: String,
    pub exported_at: String,
    pub app_version: String,
    pub payload: T,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableRole {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub instructions: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableAgent {
    #[serde(default)]
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub role_slug: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub avatar: String,
    #[serde(default)]
    pub chat_color: Option<String>,
    #[serde(default)]
    pub cli: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub model_tier: Option<ModelTier>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default = "default_true")]
    pub follow_default_llm: bool,
    #[serde(default)]
    pub fallback: Vec<LlmTarget>,
    #[serde(default)]
    pub extra_instructions: String,
    #[serde(default)]
    pub extra_dirs: Vec<String>,
    #[serde(default)]
    pub notification_mode: Option<String>,
    #[serde(default)]
    pub backup_mode: Option<String>,
    #[serde(default)]
    pub embedded_role: Option<PortableRole>,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableLayer {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub position: i64,
    pub kind: String,
    #[serde(default)]
    pub instructions: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortablePlacement {
    pub agent_slug: String,
    pub layer_slug: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default = "default_one")]
    pub max_instances: i64,
    #[serde(default)]
    pub pos_x: f64,
    #[serde(default)]
    pub pos_y: f64,
    #[serde(default)]
    pub criteria: String,
    #[serde(default)]
    pub max_worktrees: Option<i64>,
}

fn default_one() -> i64 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableGateway {
    pub key: String,
    pub kind: String,
    pub pos_x: f64,
    pub pos_y: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableEdge {
    pub from_node: String,
    pub to_node: String,
    #[serde(default = "default_link")]
    pub link: String,
    #[serde(default = "default_sync")]
    pub sync_mode: String,
    pub when_event: String,
    #[serde(default)]
    pub is_default: bool,
    pub action: String,
    pub kind: String,
    #[serde(default)]
    pub turn_limit: Option<i64>,
    #[serde(default)]
    pub curve: f64,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub position: i64,
}

fn default_link() -> String {
    "fluxo".to_string()
}

fn default_sync() -> String {
    "sincrona".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortableFlow {
    pub slug: String,
    pub name: String,
    #[serde(default)]
    pub leader_agent_slug: Option<String>,
    #[serde(default)]
    pub instructions: String,
    #[serde(default = "default_manual")]
    pub final_validation: String,
    #[serde(default)]
    pub start_x: Option<f64>,
    #[serde(default)]
    pub start_y: Option<f64>,
    #[serde(default)]
    pub end_x: Option<f64>,
    #[serde(default)]
    pub end_y: Option<f64>,
    #[serde(default)]
    pub judge_full_flow: bool,
    #[serde(default)]
    pub layers: Vec<PortableLayer>,
    #[serde(default)]
    pub placements: Vec<PortablePlacement>,
    #[serde(default)]
    pub gateways: Vec<PortableGateway>,
    #[serde(default)]
    pub edges: Vec<PortableEdge>,
    #[serde(default)]
    pub agents: Vec<PortableAgent>,
    #[serde(default)]
    pub roles: Vec<PortableRole>,
}

fn default_manual() -> String {
    "manual".to_string()
}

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

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportResult {
    pub kind: String,
    pub imported_flows: Vec<String>,
    pub imported_agents: Vec<String>,
    pub imported_roles: Vec<String>,
}

fn role_to_portable(role: &Role) -> PortableRole {
    PortableRole {
        slug: role.id.clone(),
        name: role.name.clone(),
        description: role.description.clone(),
        instructions: role.instructions.clone(),
    }
}

fn agent_to_portable(agent: &AgentProfile, role: Option<&Role>) -> PortableAgent {
    PortableAgent {
        slug: agent.id.as_str().to_string(),
        name: agent.name.clone(),
        role: agent.role.clone(),
        role_slug: agent.role_id.clone(),
        title: agent.title.clone(),
        description: agent.description.clone(),
        avatar: agent.avatar.clone(),
        chat_color: agent.chat_color.clone(),
        cli: agent.cli.clone(),
        model: agent.model.clone(),
        model_tier: agent.model_tier.clone(),
        reasoning_effort: agent.reasoning_effort.clone(),
        follow_default_llm: agent.follow_default_llm,
        fallback: agent.fallback.clone(),
        extra_instructions: agent.extra_instructions.clone(),
        extra_dirs: agent.extra_dirs.clone(),
        notification_mode: agent.notification_mode.clone(),
        backup_mode: agent.backup_mode.clone(),
        embedded_role: role.map(role_to_portable),
    }
}

fn layer_to_portable(layer: &Layer) -> PortableLayer {
    PortableLayer {
        slug: layer.id.clone(),
        name: layer.name.clone(),
        description: layer.description.clone(),
        position: layer.position,
        kind: layer.kind.clone(),
        instructions: layer.instructions.clone(),
    }
}

fn placement_to_portable(p: &Placement) -> PortablePlacement {
    PortablePlacement {
        agent_slug: p.agent_id.clone(),
        layer_slug: p.layer_id.clone(),
        instructions: p.instructions.clone(),
        max_instances: p.max_instances,
        pos_x: p.pos_x,
        pos_y: p.pos_y,
        criteria: p.criteria.clone(),
        max_worktrees: p.max_worktrees,
    }
}

fn gateway_to_portable(g: &FlowGateway) -> PortableGateway {
    PortableGateway {
        key: g.id.clone(),
        kind: g.kind.clone(),
        pos_x: g.pos_x,
        pos_y: g.pos_y,
    }
}

fn edge_to_portable(e: &FlowEdge) -> PortableEdge {
    PortableEdge {
        from_node: e.from_node.clone(),
        to_node: e.to_node.clone(),
        link: e.link.clone(),
        sync_mode: e.sync_mode.clone(),
        when_event: e.when_event.clone(),
        is_default: e.is_default,
        action: e.action.clone(),
        kind: e.kind.clone(),
        turn_limit: e.turn_limit,
        curve: e.curve,
        instructions: e.instructions.clone(),
        position: e.position,
    }
}

// Id de agente aceita só letras minúsculas e dígitos, sem os hifens de um slug.
fn portable_agent_id(slug: &str, name: &str) -> String {
    let source = if slug.is_empty() { name } else { slug };
    let id: String = canonical_agent_id(source).chars().filter(|c| c.is_ascii_lowercase() || c.is_ascii_digit()).collect();
    if id.is_empty() { FALLBACK_AGENT_ID.to_string() } else { id }
}

fn unique_flow_id(
    conn: &rusqlite::Connection,
    project_id: i64,
    base: &str,
) -> Result<String, DbError> {
    let exists = |candidate: &str| -> Result<bool, DbError> {
        Ok(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM orch_teams WHERE project_id = ?1 AND id = ?2)",
            params![project_id, candidate],
            |r| r.get(0),
        )?)
    };
    if !exists(base)? {
        return Ok(base.to_string());
    }
    for n in 2..=999 {
        let candidate = format!("{base}-{n}");
        if !exists(&candidate)? {
            return Ok(candidate);
        }
    }
    Ok(format!("{base}-copy"))
}

fn unique_gateway_id(
    conn: &rusqlite::Connection,
    project_id: i64,
    base: &str,
) -> Result<String, DbError> {
    let normalized = if base.starts_with("gw-") {
        base.to_string()
    } else {
        format!("gw-{base}")
    };
    let exists = |candidate: &str| -> Result<bool, DbError> {
        Ok(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM orch_flow_gateways WHERE project_id = ?1 AND id = ?2)",
            params![project_id, candidate],
            |r| r.get(0),
        )?)
    };
    if !exists(&normalized)? {
        return Ok(normalized);
    }
    for n in 2..=999 {
        let candidate = format!("{normalized}-{n}");
        if !exists(&candidate)? {
            return Ok(candidate);
        }
    }
    Ok(format!("gw-copy-{}", chrono::Utc::now().timestamp_micros()))
}

enum ParsedBundle {
    Role(PortableRole),
    Agent(PortableAgent),
    Flow(PortableFlow),
}

fn parse_bundle_json(raw: &str) -> Result<(&'static str, String, ParsedBundle), DbError> {
    let value: serde_json::Value = serde_json::from_str(raw)
        .map_err(|e| DbError::InvalidAgent(format!("JSON inválido: {e}")))?;
    if let Some(schema) = value.get("schema").and_then(|s| s.as_str()) {
        let payload = value
            .get("payload")
            .ok_or_else(|| DbError::InvalidAgent("Bundle sem campo payload.".into()))?;
        return match schema {
            SCHEMA_ROLE_V1 => {
                let role: PortableRole = serde_json::from_value(payload.clone())
                    .map_err(|e| DbError::InvalidAgent(format!("Role inválida: {e}")))?;
                Ok(("role", SCHEMA_ROLE_V1.to_string(), ParsedBundle::Role(role)))
            }
            SCHEMA_AGENT_V1 => {
                let agent: PortableAgent = serde_json::from_value(payload.clone())
                    .map_err(|e| DbError::InvalidAgent(format!("Agente inválido: {e}")))?;
                Ok(("agent", SCHEMA_AGENT_V1.to_string(), ParsedBundle::Agent(agent)))
            }
            SCHEMA_FLOW_V1 => {
                let flow: PortableFlow = serde_json::from_value(payload.clone())
                    .map_err(|e| DbError::InvalidAgent(format!("Fluxo inválido: {e}")))?;
                Ok(("flow", SCHEMA_FLOW_V1.to_string(), ParsedBundle::Flow(flow)))
            }
            other => Err(DbError::InvalidAgent(format!("Schema não suportado: {other}"))),
        };
    }
    // Retrocompatibilidade com JSON legado de export de agente (sem campo schema).
    let legacy_agent: PortableAgent = serde_json::from_value(value)
        .map_err(|e| DbError::InvalidAgent(format!("Formato de bundle não reconhecido: {e}")))?;
    Ok(("agent", "legacy/agent".to_string(), ParsedBundle::Agent(legacy_agent)))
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

    pub fn export_role_bundle(&self, project_id: i64, role_id: &str) -> Result<String, DbError> {
        let role = self
            .read_project_role(project_id, role_id)?
            .ok_or_else(|| DbError::InvalidAgent(format!("Papel {role_id} não encontrado.")))?;
        let env = BundleEnvelope {
            schema: SCHEMA_ROLE_V1.to_string(),
            exported_at: chrono::Utc::now().to_rfc3339(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            payload: role_to_portable(&role),
        };
        serde_json::to_string_pretty(&env).map_err(|e| DbError::InvalidAgent(e.to_string()))
    }

    pub fn export_agent_bundle(&self, project_id: i64, agent_id: &str) -> Result<String, DbError> {
        let agent = self
            .read_project_agent(project_id, agent_id)?
            .ok_or_else(|| DbError::InvalidAgent(format!("Agente {agent_id} não encontrado.")))?;
        let role = match agent.role_id.as_deref() {
            Some(rid) => self.read_project_role(project_id, rid)?,
            None => None,
        };
        let env = BundleEnvelope {
            schema: SCHEMA_AGENT_V1.to_string(),
            exported_at: chrono::Utc::now().to_rfc3339(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            payload: agent_to_portable(&agent, role.as_ref()),
        };
        serde_json::to_string_pretty(&env).map_err(|e| DbError::InvalidAgent(e.to_string()))
    }

    pub fn export_flow_bundle(&self, project_id: i64, flow_id: &str) -> Result<String, DbError> {
        // Lidos antes da trava: a conexão não é reentrante.
        let project_agents = self.list_project_agents(project_id)?;
        let project_roles = self.list_project_roles(project_id)?;
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let snap = read_snapshot_for_project(&conn, project_id)?;
        let team = snap
            .teams
            .iter()
            .find(|t| t.id == flow_id)
            .ok_or_else(|| DbError::TeamNotFound(flow_id.to_string()))?;
        let placements: Vec<_> = snap
            .placements
            .iter()
            .filter(|p| p.team_id == flow_id)
            .collect();
        let layer_ids: std::collections::HashSet<&str> =
            placements.iter().map(|p| p.layer_id.as_str()).collect();
        let layers: Vec<PortableLayer> = snap
            .layers
            .iter()
            .filter(|l| layer_ids.contains(l.id.as_str()))
            .map(layer_to_portable)
            .collect();
        let gateways: Vec<PortableGateway> = snap
            .gateways
            .iter()
            .filter(|g| g.team_id == flow_id)
            .map(gateway_to_portable)
            .collect();
        let edges: Vec<PortableEdge> = snap
            .edges
            .iter()
            .filter(|e| e.team_id == flow_id)
            .map(edge_to_portable)
            .collect();

        let agent_ids: std::collections::HashSet<&str> =
            placements.iter().map(|p| p.agent_id.as_str()).collect();
        let mut exported_agents = Vec::new();
        let mut role_ids_needed = std::collections::HashSet::new();
        for a in &project_agents {
            if agent_ids.contains(a.id.as_str()) {
                let role = a
                    .role_id
                    .as_deref()
                    .and_then(|rid| project_roles.iter().find(|r| r.id == rid));
                if let Some(r) = role {
                    role_ids_needed.insert(r.id.as_str());
                }
                exported_agents.push(agent_to_portable(a, role));
            }
        }
        let exported_roles: Vec<PortableRole> = project_roles
            .iter()
            .filter(|r| role_ids_needed.contains(r.id.as_str()))
            .map(role_to_portable)
            .collect();

        let payload = PortableFlow {
            slug: team.id.clone(),
            name: team.name.clone(),
            leader_agent_slug: team.leader_agent.clone(),
            instructions: team.instructions.clone(),
            final_validation: team.final_validation.clone(),
            start_x: team.start_x,
            start_y: team.start_y,
            end_x: team.end_x,
            end_y: team.end_y,
            judge_full_flow: team.judge_full_flow,
            layers,
            placements: placements.into_iter().map(placement_to_portable).collect(),
            gateways,
            edges,
            agents: exported_agents,
            roles: exported_roles,
        };
        let env = BundleEnvelope {
            schema: SCHEMA_FLOW_V1.to_string(),
            exported_at: chrono::Utc::now().to_rfc3339(),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            payload,
        };
        serde_json::to_string_pretty(&env).map_err(|e| DbError::InvalidAgent(e.to_string()))
    }

    pub fn preview_import_bundle(
        &self,
        target_project_id: i64,
        raw_json: &str,
    ) -> Result<ImportPreview, DbError> {
        let (kind, schema, parsed) = parse_bundle_json(raw_json)?;
        let existing_roles: std::collections::HashSet<String> = self
            .list_project_roles(target_project_id)
            .unwrap_or_default()
            .into_iter()
            .map(|r| r.id)
            .collect();
        let existing_agents: std::collections::HashSet<String> = self
            .list_project_agents(target_project_id)
            .unwrap_or_default()
            .into_iter()
            .map(|a| a.id.as_str().to_string())
            .collect();
        let existing_flows: std::collections::HashSet<String> = self
            .orchestration_for_project(target_project_id)
            .map(|s| s.teams.into_iter().map(|t| t.id).collect())
            .unwrap_or_default();

        let mut flows = Vec::new();
        let mut agents = Vec::new();
        let mut roles = Vec::new();
        let mut conflicts = Vec::new();

        match parsed {
            ParsedBundle::Role(r) => {
                let slug = if r.slug.is_empty() { role_slug(&r.name) } else { r.slug };
                roles.push(r.name.clone());
                if existing_roles.contains(&slug) {
                    conflicts.push(format!("Role: {}", r.name));
                }
            }
            ParsedBundle::Agent(a) => {
                let slug = portable_agent_id(&a.slug, &a.name);
                agents.push(a.name.clone());
                if existing_agents.contains(&slug) {
                    conflicts.push(format!("Agent: {}", a.name));
                }
                if let Some(r) = a.embedded_role {
                    roles.push(r.name.clone());
                    if existing_roles.contains(&r.slug) {
                        conflicts.push(format!("Role: {}", r.name));
                    }
                }
            }
            ParsedBundle::Flow(f) => {
                flows.push(f.name.clone());
                if existing_flows.contains(&f.slug) {
                    conflicts.push(format!("Flow: {}", f.name));
                }
                for a in f.agents {
                    agents.push(a.name.clone());
                    if existing_agents.contains(&a.slug) {
                        conflicts.push(format!("Agent: {}", a.name));
                    }
                }
                for r in f.roles {
                    roles.push(r.name.clone());
                    if existing_roles.contains(&r.slug) {
                        conflicts.push(format!("Role: {}", r.name));
                    }
                }
            }
        }

        Ok(ImportPreview {
            kind: kind.to_string(),
            schema,
            flows,
            agents,
            roles,
            conflicts,
        })
    }

    pub fn apply_import_bundle(
        &self,
        target_project_id: i64,
        raw_json: &str,
        strategy: &str,
    ) -> Result<ImportResult, DbError> {
        let (kind, _schema, parsed) = parse_bundle_json(raw_json)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, target_project_id)?;

        let mut imported_flows = Vec::new();
        let mut imported_agents = Vec::new();
        let mut imported_roles = Vec::new();

        let import_role = |tx: &rusqlite::Connection,
                           r: &PortableRole,
                           imported_roles: &mut Vec<String>|
         -> Result<String, DbError> {
            let base = if r.slug.is_empty() { role_slug(&r.name) } else { r.slug.clone() };
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM project_roles WHERE project_id = ?1 AND id = ?2)",
                params![target_project_id, base],
                |row| row.get(0),
            )?;
            let target_id = if !exists {
                base
            } else {
                match strategy {
                    "reuse" => return Ok(base),
                    "overwrite" => base,
                    _ => unique_role_id(tx, target_project_id, &base)?,
                }
            };
            tx.execute(
                "INSERT INTO project_roles (project_id, id, name, description, instructions) \
                 VALUES (?1, ?2, ?3, ?4, ?5) \
                 ON CONFLICT (project_id, id) DO UPDATE SET \
                   name = excluded.name, description = excluded.description, \
                   instructions = excluded.instructions, \
                   updated_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)",
                params![target_project_id, target_id, r.name, r.description, r.instructions],
            )?;
            imported_roles.push(r.name.clone());
            Ok(target_id)
        };

        let import_agent = |tx: &rusqlite::Connection,
                            a: &PortableAgent,
                            role_id_override: Option<String>,
                            imported_agents: &mut Vec<String>|
         -> Result<String, DbError> {
            let base = portable_agent_id(&a.slug, &a.name);
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM project_agents WHERE project_id = ?1 AND id = ?2)",
                params![target_project_id, base],
                |row| row.get(0),
            )?;
            let target_id = if !exists {
                base
            } else {
                match strategy {
                    "reuse" => return Ok(base),
                    "overwrite" => base,
                    _ => unique_agent_id(tx, target_project_id, &base)?,
                }
            };
            let agent = Agent::from_stored(&target_id)
                .ok_or_else(|| DbError::InvalidAgent(target_id.clone()))?;
            let profile = AgentProfile {
                id: agent,
                name: a.name.clone(),
                role: if a.role.is_empty() { "Agent".to_string() } else { a.role.clone() },
                role_id: role_id_override.or_else(|| a.role_slug.clone()),
                avatar: if a.avatar.is_empty() { "droplet".to_string() } else { a.avatar.clone() },
                cli: a.cli.clone(),
                model: a.model.clone(),
                model_tier: a.model_tier.clone(),
                reasoning_effort: a.reasoning_effort.clone(),
                follow_default_llm: a.follow_default_llm,
                fallback: a.fallback.clone(),
                command: String::new(),
                builtin: false,
                extra_instructions: a.extra_instructions.clone(),
                title: a.title.clone(),
                description: a.description.clone(),
                chat_color: a.chat_color.clone(),
                extra_dirs: a.extra_dirs.clone(),
                notification_mode: a.notification_mode.clone(),
                backup_mode: a.backup_mode.clone(),
            };
            insert_or_update_agent_row(tx, target_project_id, &profile)?;
            imported_agents.push(a.name.clone());
            Ok(target_id)
        };

        match parsed {
            ParsedBundle::Role(r) => {
                import_role(&tx, &r, &mut imported_roles)?;
            }
            ParsedBundle::Agent(a) => {
                let role_id = match &a.embedded_role {
                    Some(r) => Some(import_role(&tx, r, &mut imported_roles)?),
                    None => None,
                };
                import_agent(&tx, &a, role_id, &mut imported_agents)?;
            }
            ParsedBundle::Flow(f) => {
                let mut role_map = std::collections::HashMap::new();
                for r in &f.roles {
                    let new_id = import_role(&tx, r, &mut imported_roles)?;
                    role_map.insert(r.slug.clone(), new_id);
                }
                let mut agent_map = std::collections::HashMap::new();
                for a in &f.agents {
                    let mapped_role = a
                        .role_slug
                        .as_ref()
                        .and_then(|s| role_map.get(s).cloned())
                        .or_else(|| a.role_slug.clone());
                    let new_id = import_agent(&tx, a, mapped_role, &mut imported_agents)?;
                    agent_map.insert(a.slug.clone(), new_id);
                }
                for l in &f.layers {
                    tx.execute(
                        "INSERT INTO orch_layers (project_id, id, name, description, position, kind, instructions) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                         ON CONFLICT (project_id, id) DO NOTHING",
                        params![target_project_id, l.slug, l.name, l.description, l.position, l.kind, l.instructions],
                    )?;
                }
                let flow_base = if f.slug.is_empty() { role_slug(&f.name) } else { f.slug.clone() };
                let flow_exists: bool = tx.query_row(
                    "SELECT EXISTS(SELECT 1 FROM orch_teams WHERE project_id = ?1 AND id = ?2)",
                    params![target_project_id, flow_base],
                    |r| r.get(0),
                )?;
                let target_flow_id = if !flow_exists {
                    flow_base
                } else if strategy == "overwrite" {
                    flow_base
                } else {
                    unique_flow_id(&tx, target_project_id, &flow_base)?
                };
                let mapped_leader = f
                    .leader_agent_slug
                    .as_ref()
                    .and_then(|s| agent_map.get(s).cloned().or_else(|| Some(s.clone())));
                tx.execute(
                    "INSERT INTO orch_teams (project_id, id, name, position, leader_agent, instructions, \
                        final_validation, start_x, start_y, end_x, end_y, judge_full_flow) \
                     VALUES (?1, ?2, ?3, (SELECT COALESCE(MAX(position) + 1, 0) FROM orch_teams WHERE project_id = ?1), \
                        ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11) \
                     ON CONFLICT (project_id, id) DO UPDATE SET \
                        name = excluded.name, leader_agent = excluded.leader_agent, \
                        instructions = excluded.instructions, final_validation = excluded.final_validation, \
                        start_x = excluded.start_x, start_y = excluded.start_y, \
                        end_x = excluded.end_x, end_y = excluded.end_y, \
                        judge_full_flow = excluded.judge_full_flow",
                    params![
                        target_project_id,
                        target_flow_id,
                        f.name,
                        mapped_leader,
                        f.instructions,
                        f.final_validation,
                        f.start_x,
                        f.start_y,
                        f.end_x,
                        f.end_y,
                        i64::from(f.judge_full_flow),
                    ],
                )?;
                if flow_exists && strategy == "overwrite" {
                    tx.execute(
                        "DELETE FROM orch_flow_edges WHERE project_id = ?1 AND team_id = ?2",
                        params![target_project_id, target_flow_id],
                    )?;
                    tx.execute(
                        "DELETE FROM orch_flow_gateways WHERE project_id = ?1 AND team_id = ?2",
                        params![target_project_id, target_flow_id],
                    )?;
                }
                for p in &f.placements {
                    let mapped_agent = agent_map
                        .get(&p.agent_slug)
                        .cloned()
                        .unwrap_or_else(|| p.agent_slug.clone());
                    tx.execute(
                        "INSERT INTO orch_placements (project_id, agent_id, team_id, layer_id, instructions, \
                            max_instances, pos_x, pos_y, criteria, max_worktrees) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
                         ON CONFLICT (project_id, agent_id) DO UPDATE SET \
                            team_id = excluded.team_id, layer_id = excluded.layer_id, \
                            instructions = excluded.instructions, max_instances = excluded.max_instances, \
                            pos_x = excluded.pos_x, pos_y = excluded.pos_y, \
                            criteria = excluded.criteria, max_worktrees = excluded.max_worktrees",
                        params![
                            target_project_id,
                            mapped_agent,
                            target_flow_id,
                            p.layer_slug,
                            p.instructions,
                            p.max_instances,
                            p.pos_x,
                            p.pos_y,
                            p.criteria,
                            p.max_worktrees,
                        ],
                    )?;
                }
                let mut gw_map = std::collections::HashMap::new();
                for g in &f.gateways {
                    let new_gw = unique_gateway_id(&tx, target_project_id, &g.key)?;
                    tx.execute(
                        "INSERT INTO orch_flow_gateways (project_id, id, team_id, kind, pos_x, pos_y) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                        params![target_project_id, new_gw, target_flow_id, g.kind, g.pos_x, g.pos_y],
                    )?;
                    gw_map.insert(g.key.clone(), new_gw);
                }
                let remap_node = |node: &str| -> String {
                    if let Some(gw) = gw_map.get(node) {
                        gw.clone()
                    } else if let Some(a) = agent_map.get(node) {
                        a.clone()
                    } else {
                        node.to_string()
                    }
                };
                for e in &f.edges {
                    let from_node = remap_node(&e.from_node);
                    let to_node = remap_node(&e.to_node);
                    tx.execute(
                        "INSERT INTO orch_flow_edges (project_id, team_id, from_node, to_node, \
                            link, sync_mode, when_event, is_default, action, kind, turn_limit, curve, instructions, position) \
                         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14) \
                         ON CONFLICT DO NOTHING",
                        params![
                            target_project_id,
                            target_flow_id,
                            from_node,
                            to_node,
                            e.link,
                            e.sync_mode,
                            e.when_event,
                            i64::from(e.is_default),
                            e.action,
                            e.kind,
                            e.turn_limit,
                            e.curve,
                            e.instructions,
                            e.position,
                        ],
                    )?;
                }
                imported_flows.push(f.name.clone());
            }
        }

        tx.commit()?;
        Ok(ImportResult {
            kind: kind.to_string(),
            imported_flows,
            imported_agents,
            imported_roles,
        })
    }

    pub fn clone_from_project(
        &self,
        source_project_id: i64,
        target_project_id: i64,
        kind: &str,
        ids: &[String],
    ) -> Result<ImportResult, DbError> {
        let mut imported_flows = Vec::new();
        let mut imported_agents = Vec::new();
        let mut imported_roles = Vec::new();

        match kind {
            "role" => {
                for id in ids {
                    let bundle = self.export_role_bundle(source_project_id, id)?;
                    let res = self.apply_import_bundle(target_project_id, &bundle, "clone")?;
                    imported_roles.extend(res.imported_roles);
                }
            }
            "agent" => {
                for id in ids {
                    let bundle = self.export_agent_bundle(source_project_id, id)?;
                    let res = self.apply_import_bundle(target_project_id, &bundle, "clone")?;
                    imported_agents.extend(res.imported_agents);
                    imported_roles.extend(res.imported_roles);
                }
            }
            "flow" => {
                for id in ids {
                    let bundle = self.export_flow_bundle(source_project_id, id)?;
                    let res = self.apply_import_bundle(target_project_id, &bundle, "reuse")?;
                    imported_flows.extend(res.imported_flows);
                    imported_agents.extend(res.imported_agents);
                    imported_roles.extend(res.imported_roles);
                }
            }
            "all" => {
                let src_roles = self.list_project_roles(source_project_id)?;
                for r in src_roles {
                    let bundle = self.export_role_bundle(source_project_id, &r.id)?;
                    let res = self.apply_import_bundle(target_project_id, &bundle, "reuse")?;
                    imported_roles.extend(res.imported_roles);
                }
                let src_agents = self.list_project_agents(source_project_id)?;
                for a in src_agents {
                    let bundle = self.export_agent_bundle(source_project_id, a.id.as_str())?;
                    let res = self.apply_import_bundle(target_project_id, &bundle, "reuse")?;
                    imported_agents.extend(res.imported_agents);
                }
                let src_snap = self.orchestration_for_project(source_project_id)?;
                for t in src_snap.teams {
                    let bundle = self.export_flow_bundle(source_project_id, &t.id)?;
                    // Agentes e papéis já vieram acima: "clone" criaria um segundo elenco.
                    let res = self.apply_import_bundle(target_project_id, &bundle, "reuse")?;
                    imported_flows.extend(res.imported_flows);
                }
            }
            other => {
                return Err(DbError::InvalidAgent(format!(
                    "Tipo de clonagem inválido: {other}"
                )));
            }
        }

        // Copy default orch_settings if target project doesn't have any yet.
        // A trava precisa cair ao fim desta instrução: as chamadas seguintes abrem a própria.
        let has_settings: bool = self.conn()?.query_row(
            "SELECT EXISTS(SELECT 1 FROM orch_settings WHERE project_id = ?1)",
            [target_project_id],
            |r| r.get(0),
        )?;
        if !has_settings {
            let src_snap = self.orchestration_for_project(source_project_id)?;
            self.save_settings_for_project(target_project_id, &src_snap.settings)?;
        }

        Ok(ImportResult {
            kind: kind.to_string(),
            imported_flows,
            imported_agents,
            imported_roles,
        })
    }
}
