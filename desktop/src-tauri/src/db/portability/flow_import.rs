use std::collections::HashMap;

use rusqlite::params;

use crate::db::error::DbError;
use crate::db::free_id::FreeId;
use crate::db::orchestration::ensure_settings;

use super::import::{BundleImporter, ImportStrategy};
use super::model::{PortableFlow, PortableGateway, PortableLayer};

const FLOW_ID: FreeId = FreeId::hyphenated("SELECT EXISTS(SELECT 1 FROM orch_teams WHERE project_id = ?1 AND id = ?2)");
const GATEWAY_ID: FreeId =
    FreeId::hyphenated("SELECT EXISTS(SELECT 1 FROM orch_flow_gateways WHERE project_id = ?1 AND id = ?2)");
const GATEWAY_PREFIX: &str = "gw-";
// As conexões vêm primeiro: apontam para as posições e os gateways.
const FLOW_CONTENT_TABLES: [&str; 3] = ["orch_flow_edges", "orch_flow_gateways", "orch_placements"];

// De qual id do pacote cada peça veio e com qual ficou no projeto.
struct FlowIds {
    flow: String,
    nodes: HashMap<String, String>,
}

impl FlowIds {
    fn node(&self, original: &str) -> String {
        self.nodes.get(original).cloned().unwrap_or_else(|| original.to_string())
    }
}

impl BundleImporter<'_> {
    pub(super) fn import_flow(&mut self, flow: &PortableFlow) -> Result<(), DbError> {
        let agents = self.import_flow_people(flow)?;
        self.insert_layers(&flow.layers)?;
        let mut ids = FlowIds { flow: self.flow_id(&flow.id())?, nodes: agents };
        if self.strategy == ImportStrategy::Overwrite {
            self.clear_flow(&ids.flow)?;
        }
        // Um projeto sem configurações ainda receberia o fluxo padrão, que puxaria estes agentes para si.
        ensure_settings(self.conn, self.project_id)?;
        self.upsert_team(flow, &ids)?;
        self.insert_placements(flow, &ids)?;
        for gateway in &flow.gateways {
            let id = self.insert_gateway(gateway, &ids.flow)?;
            ids.nodes.insert(gateway.key.clone(), id);
        }
        self.insert_edges(flow, &ids)?;
        self.result.imported_flows.push(flow.name.clone());
        Ok(())
    }

    fn import_flow_people(&mut self, flow: &PortableFlow) -> Result<HashMap<String, String>, DbError> {
        let mut roles = HashMap::new();
        for role in &flow.roles {
            roles.insert(role.slug.clone(), self.import_role(role)?);
        }
        let mut agents = HashMap::new();
        for agent in &flow.agents {
            let role_id = agent.role_slug.as_ref().map(|slug| roles.get(slug).unwrap_or(slug).clone());
            agents.insert(agent.slug.clone(), self.import_agent(agent, role_id, true)?);
        }
        Ok(agents)
    }

    fn insert_layers(&self, layers: &[PortableLayer]) -> Result<(), DbError> {
        for layer in layers {
            self.conn.execute(
                "INSERT INTO orch_layers (project_id, id, name, description, position, kind, instructions) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) \
                 ON CONFLICT (project_id, id) DO NOTHING",
                params![
                    self.project_id,
                    layer.slug,
                    layer.name,
                    layer.description,
                    layer.position,
                    layer.kind,
                    layer.instructions
                ],
            )?;
        }
        Ok(())
    }

    fn flow_id(&self, base: &str) -> Result<String, DbError> {
        match self.strategy {
            ImportStrategy::Overwrite => Ok(base.to_string()),
            ImportStrategy::Reuse | ImportStrategy::Clone => FLOW_ID.next(self.conn, self.project_id, base),
        }
    }

    fn clear_flow(&self, flow_id: &str) -> Result<(), DbError> {
        for table in FLOW_CONTENT_TABLES {
            self.conn.execute(
                &format!("DELETE FROM {table} WHERE project_id = ?1 AND team_id = ?2"),
                params![self.project_id, flow_id],
            )?;
        }
        Ok(())
    }

    fn upsert_team(&self, flow: &PortableFlow, ids: &FlowIds) -> Result<(), DbError> {
        let name = match ids.flow.strip_prefix(&flow.id()).filter(|suffix| !suffix.is_empty()) {
            Some(suffix) => format!("{} {}", flow.name, suffix.trim_start_matches('-')),
            None => flow.name.clone(),
        };
        self.conn.execute(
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
                self.project_id,
                ids.flow,
                name,
                flow.leader_agent_slug.as_deref().map(|leader| ids.node(leader)),
                flow.instructions,
                flow.final_validation,
                flow.start_x,
                flow.start_y,
                flow.end_x,
                flow.end_y,
                i64::from(flow.judge_full_flow),
            ],
        )?;
        Ok(())
    }

    fn insert_placements(&self, flow: &PortableFlow, ids: &FlowIds) -> Result<(), DbError> {
        for placement in &flow.placements {
            self.conn.execute(
                "INSERT INTO orch_placements (project_id, agent_id, team_id, layer_id, instructions, \
                    max_instances, pos_x, pos_y, criteria, max_worktrees) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10) \
                 ON CONFLICT (project_id, agent_id) DO UPDATE SET \
                    team_id = excluded.team_id, layer_id = excluded.layer_id, \
                    instructions = excluded.instructions, max_instances = excluded.max_instances, \
                    pos_x = excluded.pos_x, pos_y = excluded.pos_y, \
                    criteria = excluded.criteria, max_worktrees = excluded.max_worktrees",
                params![
                    self.project_id,
                    ids.node(&placement.agent_slug),
                    ids.flow,
                    placement.layer_slug,
                    placement.instructions,
                    placement.max_instances,
                    placement.pos_x,
                    placement.pos_y,
                    placement.criteria,
                    placement.max_worktrees,
                ],
            )?;
        }
        Ok(())
    }

    fn insert_gateway(&self, gateway: &PortableGateway, flow_id: &str) -> Result<String, DbError> {
        let base = match gateway.key.starts_with(GATEWAY_PREFIX) {
            true => gateway.key.clone(),
            false => format!("{GATEWAY_PREFIX}{}", gateway.key),
        };
        let id = GATEWAY_ID.next(self.conn, self.project_id, &base)?;
        self.conn.execute(
            "INSERT INTO orch_flow_gateways (project_id, id, team_id, kind, pos_x, pos_y) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![self.project_id, id, flow_id, gateway.kind, gateway.pos_x, gateway.pos_y],
        )?;
        Ok(id)
    }

    fn insert_edges(&self, flow: &PortableFlow, ids: &FlowIds) -> Result<(), DbError> {
        for edge in &flow.edges {
            self.conn.execute(
                "INSERT INTO orch_flow_edges (project_id, team_id, from_node, to_node, \
                    link, sync_mode, when_event, is_default, action, kind, turn_limit, curve, instructions, position) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14) \
                 ON CONFLICT DO NOTHING",
                params![
                    self.project_id,
                    ids.flow,
                    ids.node(&edge.from_node),
                    ids.node(&edge.to_node),
                    edge.link,
                    edge.sync_mode,
                    edge.when_event,
                    i64::from(edge.is_default),
                    edge.action,
                    edge.kind,
                    edge.turn_limit,
                    edge.curve,
                    edge.instructions,
                    edge.position,
                ],
            )?;
        }
        Ok(())
    }
}
