use std::collections::HashSet;

use rusqlite::Connection;

use crate::agents::AgentProfile;
use crate::db::connection::Db;
use crate::db::error::DbError;
use crate::db::orchestration::{
    ensure_project, read_snapshot_for_project, FlowEdge, FlowGateway, Layer, Placement,
};
use crate::db::project_agents::{list_agent_rows, read_agent_row};
use crate::db::project_roles::{list_role_rows, read_role_row};
use crate::roles::Role;

use super::bundle::Bundle;
use super::error::BundleError;
use super::model::{
    PortableAgent, PortableEdge, PortableFlow, PortableGateway, PortableLayer, PortablePlacement, PortableRole,
};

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
        economy_model: agent.economy_model.clone(),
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

pub(super) fn role_bundle(conn: &Connection, project_id: i64, role_id: &str) -> Result<Bundle, DbError> {
    let role = read_role_row(conn, project_id, role_id)?
        .ok_or_else(|| BundleError::RoleNotFound(role_id.to_string()))?;
    Ok(Bundle::role(role_to_portable(&role)))
}

pub(super) fn agent_bundle(conn: &Connection, project_id: i64, agent_id: &str) -> Result<Bundle, DbError> {
    let agent = read_agent_row(conn, project_id, agent_id)?
        .ok_or_else(|| BundleError::AgentNotFound(agent_id.to_string()))?;
    let role = match agent.role_id.as_deref() {
        Some(role_id) => read_role_row(conn, project_id, role_id)?,
        None => None,
    };
    Ok(Bundle::agent(agent_to_portable(&agent, role.as_ref())))
}

pub(super) fn flow_bundle(conn: &Connection, project_id: i64, flow_id: &str) -> Result<Bundle, DbError> {
    ensure_project(conn, project_id)?;
    let snapshot = read_snapshot_for_project(conn, project_id)?;
    let team = snapshot
        .teams
        .iter()
        .find(|team| team.id == flow_id)
        .ok_or_else(|| DbError::TeamNotFound(flow_id.to_string()))?;
    let placements: Vec<_> = snapshot.placements.iter().filter(|p| p.team_id == flow_id).collect();
    let layer_ids: HashSet<&str> = placements.iter().map(|p| p.layer_id.as_str()).collect();
    let (agents, roles) = flow_people(conn, project_id, &placements)?;
    Ok(Bundle::flow(PortableFlow {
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
        layers: snapshot
            .layers
            .iter()
            .filter(|layer| layer_ids.contains(layer.id.as_str()))
            .map(layer_to_portable)
            .collect(),
        placements: placements.into_iter().map(placement_to_portable).collect(),
        gateways: snapshot.gateways.iter().filter(|g| g.team_id == flow_id).map(gateway_to_portable).collect(),
        edges: snapshot.edges.iter().filter(|e| e.team_id == flow_id).map(edge_to_portable).collect(),
        agents,
        roles,
    }))
}

fn flow_people(
    conn: &Connection,
    project_id: i64,
    placements: &[&Placement],
) -> Result<(Vec<PortableAgent>, Vec<PortableRole>), DbError> {
    let placed: HashSet<&str> = placements.iter().map(|p| p.agent_id.as_str()).collect();
    let mut agents = list_agent_rows(conn, project_id)?;
    agents.retain(|agent| placed.contains(agent.id.as_str()));
    let mut roles = list_role_rows(conn, project_id)?;
    roles.retain(|role| agents.iter().any(|agent| agent.role_id.as_deref() == Some(role.id.as_str())));
    let portable_agents = agents
        .iter()
        .map(|agent| {
            let role = roles.iter().find(|role| agent.role_id.as_deref() == Some(role.id.as_str()));
            agent_to_portable(agent, role)
        })
        .collect();
    Ok((portable_agents, roles.iter().map(role_to_portable).collect()))
}

impl Db {
    pub fn export_role_bundle(&self, project_id: i64, role_id: &str) -> Result<String, DbError> {
        role_bundle(&*self.read_conn()?, project_id, role_id)?.to_json()
    }

    pub fn export_agent_bundle(&self, project_id: i64, agent_id: &str) -> Result<String, DbError> {
        agent_bundle(&*self.read_conn()?, project_id, agent_id)?.to_json()
    }

    pub fn export_flow_bundle(&self, project_id: i64, flow_id: &str) -> Result<String, DbError> {
        flow_bundle(&*self.read_conn()?, project_id, flow_id)?.to_json()
    }
}
