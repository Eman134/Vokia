use super::{build_flow_context_anchor, match_room_flow};
use crate::agents::AgentRegistry;
use crate::db::{
    EphemeralMember, EphemeralRoom, Layer, OrchestrationSettings,
    OrchestrationSnapshot, Placement, Team as FlowTeam,
};
use crate::i18n::Locale;

fn sample_snapshot() -> OrchestrationSnapshot {
    OrchestrationSnapshot {
        settings: OrchestrationSettings::default(),
        layers: vec![
            Layer {
                id: "plan".into(),
                name: "Planejamento".into(),
                description: String::new(),
                position: 0,
                kind: "planejar".into(),
                instructions: String::new(),
            },
            Layer {
                id: "impl".into(),
                name: "Implementação".into(),
                description: String::new(),
                position: 1,
                kind: "implementar".into(),
                instructions: String::new(),
            },
        ],
        teams: vec![FlowTeam {
            id: "sw".into(),
            name: "Software Engineer".into(),
            position: 0,
            leader_agent: Some("argo".into()),
            instructions: "Planejar antes de implementar.".into(),
            final_validation: "manual".into(),
            start_x: None,
            start_y: None,
            end_x: None,
            end_y: None,
            judge_full_flow: false,
        }],
        placements: vec![
            Placement {
                agent_id: "argo".into(),
                team_id: "sw".into(),
                layer_id: "plan".into(),
                instructions: String::new(),
                max_instances: 1,
                pos_x: 0.0,
                pos_y: 0.0,
                criteria: String::new(),
                max_worktrees: None,
            },
            Placement {
                agent_id: "flint".into(),
                team_id: "sw".into(),
                layer_id: "impl".into(),
                instructions: String::new(),
                max_instances: 1,
                pos_x: 0.0,
                pos_y: 0.0,
                criteria: String::new(),
                max_worktrees: None,
            },
        ],
        edges: Vec::new(),
        gateways: Vec::new(),
        task_stages: Vec::new(),
    }
}

#[test]
fn matches_room_members_to_registered_flow_and_builds_anchor() {
    let dir = crate::test_dirs::temp_dir().join("vokia-ephemeral-ctx-test");
    let team = AgentRegistry::load(&dir).team().expect("team");
    let snapshot = sample_snapshot();
    let room = EphemeralRoom {
        id: "r1".into(),
        kind: "channel".into(),
        title: "Flow test".into(),
        project_id: None,
        members: vec![
            EphemeralMember {
                project_id: None,
                agent_id: "argo".into(),
                agent_name: Some("Argo".into()),
                avatar: None,
            },
            EphemeralMember {
                project_id: None,
                agent_id: "flint".into(),
                agent_name: Some("Flint".into()),
                avatar: None,
            },
        ],
        instructions: String::new(),
        auto_cleanup_hours: None,
        created_at: 0,
        last_activity_at: 0,
        is_temporary: false,
        provider_id: Some("claude".into()),
        model: None,
        reasoning_effort: None,
        is_concluded: false,
    };

    let matched = match_room_flow(&room, Some(&snapshot)).expect("matched flow");
    assert_eq!(matched.name, "Software Engineer");
    assert_eq!(matched.leader_id.as_deref(), Some("argo"));

    let anchor = build_flow_context_anchor(Locale::PtBr, &room, Some(&team), Some(&snapshot), "argo");
    assert!(anchor.contains("Flow ativo nesta thread: \"Software Engineer\""));
    assert!(anchor.contains("Argo (id: argo) [líder, você]"));
    assert!(anchor.contains("Flint (id: flint)"));
    assert!(anchor.contains("camada: Implementação"));
}
