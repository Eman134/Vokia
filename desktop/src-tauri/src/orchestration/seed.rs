use crate::agents::{Agent, Team};
use crate::db::{
    Db, DbError, FlowEdgeDraft, FlowGatewayDraft, FlowPoint, LayerDraft, OrchestrationSeed,
    OrchestrationSettings, PlacementDraft, TeamDraft, FLOW_END, FLOW_START, GATEWAY_PARALLEL,
    LINK_FLOW,
};

const TEAM_ID: &str = "flow";
const TEAM_NAME: &str = "Flow";
const VIGIL_ID: &str = "vigil";
const LEADER_KIND: &str = "planejar";
const IMPLEMENTATION_KIND: &str = "implementar";
const REVIEW_KIND: &str = "revisar";
const LEADER_LAYER_ID: &str = "lideranca";
const IMPLEMENTATION_LAYER_ID: &str = "implementacao";
const REVIEW_LAYER_ID: &str = "revisao";
const LEADER_MAX_INSTANCES: i64 = 2;
const IMPLEMENTATION_MAX_INSTANCES: i64 = 3;
const REVIEW_MAX_INSTANCES: i64 = 2;

const START_EVENT: &str = "plano_aprovado";
const DONE_EVENT: &str = "tarefa_concluida";
const SYNC_MODE: &str = "sincrona";
const ACTION_DELEGATE: &str = "delegar";
const ACTION_ESCALATE: &str = "escalar";

const CENTER_X: f64 = 800.0;
const START_Y: f64 = 60.0;
const FIRST_ROW_Y: f64 = 175.0;
const ROW_STEP_Y: f64 = 135.0;
const GATEWAY_STEP_Y: f64 = 115.0;
const COL_STEP_X: f64 = 224.0;

pub(crate) fn build(team: &Team) -> OrchestrationSeed {
    let mut placements: Vec<PlacementDraft> = team
        .ids()
        .filter(|agent| !agent.is_outside_map())
        .map(|agent| {
            let layer = layer_of(agent);
            PlacementDraft {
                agent_id: agent.as_str().to_string(),
                team_id: TEAM_ID.to_string(),
                layer_id: layer.to_string(),
                instructions: String::new(),
                max_instances: default_instances_for(layer),
                pos_x: None,
                pos_y: None,
                criteria: String::new(),
                max_worktrees: None,
            }
        })
        .collect();

    let (leader_agent, start, end, gateways, edges) = build_default_graph(&mut placements);

    OrchestrationSeed {
        settings: OrchestrationSettings::default(),
        layers: vec![
            layer("Liderança", "planeja e delega", LEADER_KIND),
            layer("Implementação", "escreve o código", IMPLEMENTATION_KIND),
            layer("Revisão", "testa e aprova", REVIEW_KIND),
        ],
        team: TeamDraft {
            id: None,
            name: TEAM_NAME.to_string(),
            instructions: None,
        },
        leader_agent,
        start,
        end,
        placements,
        gateways,
        edges,
    }
}

fn build_default_graph(
    placements: &mut [PlacementDraft],
) -> (
    Option<String>,
    Option<FlowPoint>,
    Option<FlowPoint>,
    Vec<FlowGatewayDraft>,
    Vec<FlowEdgeDraft>,
) {
    if placements.is_empty() {
        return (None, None, None, Vec::new(), Vec::new());
    }

    // Agrupa índices por camada na ordem do fluxo; se a primeira camada tiver mais de um agente,
    // o primeiro vira líder isolado na linha 0 para o início ter saída única até o líder.
    let layer_order = [
        (LEADER_LAYER_ID, LEADER_KIND),
        (IMPLEMENTATION_LAYER_ID, IMPLEMENTATION_KIND),
        (REVIEW_LAYER_ID, REVIEW_KIND),
    ];
    let mut stages: Vec<(Vec<usize>, &'static str)> = Vec::new();
    for (layer_id, kind) in layer_order {
        let members: Vec<usize> = placements
            .iter()
            .enumerate()
            .filter(|(_, p)| p.layer_id == layer_id)
            .map(|(idx, _)| idx)
            .collect();
        if members.is_empty() {
            continue;
        }
        if stages.is_empty() && members.len() > 1 {
            stages.push((vec![members[0]], kind));
            stages.push((members[1..].to_vec(), kind));
        } else {
            stages.push((members, kind));
        }
    }

    let leader_id = placements[stages[0].0[0]].agent_id.clone();
    let mut gateways = Vec::new();
    let mut edges = Vec::new();
    let mut y = FIRST_ROW_Y;
    let mut previous_anchor = FLOW_START.to_string();
    let mut previous_kind = LEADER_KIND;

    for (stage_index, (indices, kind)) in stages.iter().enumerate() {
        let event = if stage_index == 0 { START_EVENT } else { DONE_EVENT };
        if indices.len() == 1 {
            let idx = indices[0];
            placements[idx].pos_x = Some(CENTER_X);
            placements[idx].pos_y = Some(y);
            let agent_id = placements[idx].agent_id.clone();
            edges.push(flow_edge(&previous_anchor, &agent_id, event, ACTION_DELEGATE, kind));
            previous_anchor = agent_id;
            previous_kind = kind;
            y += ROW_STEP_Y;
        } else {
            let split_id = format!("gw-split-{stage_index}");
            gateways.push(FlowGatewayDraft {
                id: split_id.clone(),
                kind: GATEWAY_PARALLEL.to_string(),
                pos_x: CENTER_X,
                pos_y: y,
            });
            edges.push(flow_edge(&previous_anchor, &split_id, event, ACTION_DELEGATE, kind));
            y += GATEWAY_STEP_Y;

            let start_x = CENTER_X - ((indices.len() as f64 - 1.0) * COL_STEP_X) / 2.0;
            let join_id = format!("gw-join-{stage_index}");
            for (col, &idx) in indices.iter().enumerate() {
                placements[idx].pos_x = Some(start_x + col as f64 * COL_STEP_X);
                placements[idx].pos_y = Some(y);
                let agent_id = placements[idx].agent_id.clone();
                edges.push(flow_edge(&split_id, &agent_id, DONE_EVENT, ACTION_DELEGATE, kind));
                edges.push(flow_edge(&agent_id, &join_id, DONE_EVENT, ACTION_DELEGATE, kind));
            }
            y += GATEWAY_STEP_Y;

            gateways.push(FlowGatewayDraft {
                id: join_id.clone(),
                kind: GATEWAY_PARALLEL.to_string(),
                pos_x: CENTER_X,
                pos_y: y,
            });
            previous_anchor = join_id;
            previous_kind = kind;
            y += GATEWAY_STEP_Y;
        }
    }

    edges.push(flow_edge(
        &previous_anchor,
        FLOW_END,
        DONE_EVENT,
        ACTION_ESCALATE,
        previous_kind,
    ));

    (
        Some(leader_id),
        Some(FlowPoint { x: CENTER_X, y: START_Y }),
        Some(FlowPoint { x: CENTER_X, y }),
        gateways,
        edges,
    )
}

fn flow_edge(from: &str, to: &str, when_event: &str, action: &str, kind: &str) -> FlowEdgeDraft {
    FlowEdgeDraft {
        from_node: from.to_string(),
        to_node: to.to_string(),
        link: LINK_FLOW.to_string(),
        sync_mode: SYNC_MODE.to_string(),
        when_event: when_event.to_string(),
        is_default: true,
        action: action.to_string(),
        kind: kind.to_string(),
        turn_limit: None,
        curve: 0.0,
        instructions: String::new(),
    }
}

// Roda a cada início: flows sem líder gravado recebem o primeiro agente planejar do elenco.
pub(crate) fn fill_missing_leaders(db: &Db, team: &Team) -> Result<(), DbError> {
    let roster: Vec<String> = team.ids().map(|id| id.as_str().to_string()).collect();
    db.fill_missing_team_leaders(&roster)
}

fn default_instances_for(layer_id: &str) -> i64 {
    match layer_id {
        LEADER_LAYER_ID => LEADER_MAX_INSTANCES,
        REVIEW_LAYER_ID => REVIEW_MAX_INSTANCES,
        _ => IMPLEMENTATION_MAX_INSTANCES,
    }
}

fn layer_of(agent: &Agent) -> &'static str {
    if *agent == Agent::argo() {
        LEADER_LAYER_ID
    } else if agent.as_str() == VIGIL_ID {
        REVIEW_LAYER_ID
    } else {
        IMPLEMENTATION_LAYER_ID
    }
}

fn layer(name: &str, description: &str, kind: &str) -> LayerDraft {
    LayerDraft {
        id: None,
        name: name.to_string(),
        description: description.to_string(),
        kind: kind.to_string(),
        instructions: String::new(),
    }
}

#[cfg(test)]
#[path = "../../tests/orchestration_seed_tests.rs"]
mod tests;
