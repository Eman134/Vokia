use super::constants::{ACTION_CONSULT, ACTION_ESCALATE, Bounds, EDGE_ACTION_VALUES, FLOW_CANVAS_SIZE, FLOW_END, FLOW_START, GATEWAY_ID_PREFIX, GATEWAY_KIND_VALUES, INSTRUCTIONS_MAX_CHARS, LINK_COMMUNICATION, LINK_VALUES, REQUEST_KIND_VALUES, SYNC_MODE_VALUES, TURN_LIMIT, WHEN_EVENT_VALUES, is_orchestrator};
use super::drafts::TeamFlowDraft;
use super::super::error::DbError;

pub(super) fn check_one_of(field: &'static str, value: &str, allowed: &[&str]) -> Result<(), DbError> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        Err(DbError::InvalidOrchestrationField {
            field,
            value: value.to_string(),
        })
    }
}

pub(super) fn check_bounds(bounds: &Bounds, value: i64) -> Result<(), DbError> {
    if (bounds.min..=bounds.max).contains(&value) {
        Ok(())
    } else {
        Err(DbError::OrchestrationOutOfRange {
            field: bounds.field,
            min: bounds.min,
            max: bounds.max,
        })
    }
}

pub(super) fn check_instructions(text: &str) -> Result<(), DbError> {
    if text.chars().count() > INSTRUCTIONS_MAX_CHARS {
        Err(DbError::OrchestrationInstructionsTooLong {
            max: INSTRUCTIONS_MAX_CHARS,
        })
    } else {
        Ok(())
    }
}

pub(super) fn check_name(name: &str) -> Result<(), DbError> {
    if name.trim().is_empty() {
        Err(DbError::OrchestrationNameEmpty)
    } else {
        Ok(())
    }
}

// Mesma normalização de nome do elenco de agentes (acentos e caixa), separada por hífen.
pub(super) fn slug_of(name: &str) -> Result<String, DbError> {
    let slug = crate::agents::name_key(name)
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        Err(DbError::OrchestrationNameEmpty)
    } else {
        Ok(slug)
    }
}

pub(super) fn flow_field_error(field: &'static str, value: &str) -> DbError {
    DbError::InvalidOrchestrationField {
        field,
        value: value.to_string(),
    }
}

// Forma do rascunho que o banco não aceitaria de qualquer jeito; as regras de fluxo (V1 a V7) ficam em flow_validation.
pub(super) fn check_flow_shape(draft: &TeamFlowDraft) -> Result<(), DbError> {
    let mut agents = std::collections::HashSet::new();
    for node in &draft.nodes {
        if is_orchestrator(&node.agent_id) {
            return Err(DbError::OrchestratorNotPlaceable);
        }
        if !agents.insert(node.agent_id.as_str()) {
            return Err(flow_field_error("nodes", &node.agent_id));
        }
        check_canvas("pos_x", node.pos_x)?;
        check_canvas("pos_y", node.pos_y)?;
    }
    let mut gateways = std::collections::HashSet::new();
    for gateway in &draft.gateways {
        let valid_id = gateway.id.starts_with(GATEWAY_ID_PREFIX)
            && !agents.contains(gateway.id.as_str())
            && gateways.insert(gateway.id.as_str());
        if !valid_id {
            return Err(flow_field_error("gateways", &gateway.id));
        }
        check_one_of("gateway_kind", &gateway.kind, GATEWAY_KIND_VALUES)?;
        check_canvas("pos_x", gateway.pos_x)?;
        check_canvas("pos_y", gateway.pos_y)?;
    }
    let mut pairs = std::collections::HashSet::new();
    for edge in &draft.edges {
        check_one_of("link", &edge.link, LINK_VALUES)?;
        check_one_of("sync_mode", &edge.sync_mode, SYNC_MODE_VALUES)?;
        check_one_of("when_event", &edge.when_event, WHEN_EVENT_VALUES)?;
        check_one_of("action", &edge.action, EDGE_ACTION_VALUES)?;
        check_one_of("kind", &edge.kind, REQUEST_KIND_VALUES)?;
        if let Some(turn_limit) = edge.turn_limit {
            check_bounds(&TURN_LIMIT, turn_limit)?;
        }
        check_instructions(&edge.instructions)?;
        let consults = edge.action == ACTION_CONSULT;
        let shape_ok = edge.from_node != edge.to_node
            && edge.to_node != FLOW_START
            && edge.from_node != FLOW_END
            && (edge.action == ACTION_ESCALATE) == (edge.to_node == FLOW_END)
            && consults == (edge.link == LINK_COMMUNICATION)
            && pairs.insert((edge.from_node.as_str(), edge.to_node.as_str()));
        if !shape_ok {
            return Err(flow_field_error("edges", &edge.from_node));
        }
    }
    for point in [&draft.start, &draft.end].into_iter().flatten() {
        check_canvas("x", point.x)?;
        check_canvas("y", point.y)?;
    }
    Ok(())
}

pub(super) fn check_canvas(field: &'static str, value: f64) -> Result<(), DbError> {
    if (0.0..=FLOW_CANVAS_SIZE).contains(&value) {
        Ok(())
    } else {
        Err(DbError::OrchestrationOutOfRange {
            field,
            min: 0,
            max: FLOW_CANVAS_SIZE as i64,
        })
    }
}
