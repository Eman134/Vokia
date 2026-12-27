use super::{build_consistent_prompt, build_flow_context_anchor, match_room_flow};
use crate::agents::AgentRegistry;
use crate::db::{
    EphemeralMember, EphemeralMessage, EphemeralRoom, Layer, OrchestrationSettings,
    OrchestrationSnapshot, Placement, Team as FlowTeam,
};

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

    let anchor = build_flow_context_anchor(&room, Some(&team), Some(&snapshot), "argo");
    assert!(anchor.contains("Flow ativo nesta thread: \"Software Engineer\""));
    assert!(anchor.contains("Argo (id: argo) [líder, você]"));
    assert!(anchor.contains("Flint (id: flint)"));
    assert!(anchor.contains("camada: Implementação"));
}

#[test]
fn compacts_old_history_on_fresh_turn_and_keeps_anchor_on_resume() {
    let history: Vec<EphemeralMessage> = (1..=8)
        .map(|i| EphemeralMessage {
            id: i,
            room_id: "r1".into(),
            from_agent: if i % 2 == 1 { "user".into() } else { "flint".into() },
            to_agent: "argo".into(),
            text: format!("Mensagem número {i}"),
            activity: None,
            usage: None,
            created_at: i,
        })
        .collect();

    let fresh = build_consistent_prompt(
        "Flow ativo nesta thread: \"Software Engineer\"",
        &history,
        "argo",
        "Usuário",
        "quem compoe esse flow?",
        false,
        false,
    );
    assert!(fresh.contains("[Contexto da thread]"));
    assert!(fresh.contains("[Resumo compacto do histórico anterior]"));
    assert!(fresh.contains("[Mensagens recentes]"));

    let resumed = build_consistent_prompt(
        "Flow ativo nesta thread: \"Software Engineer\"",
        &history,
        "argo",
        "Usuário",
        "e da onde tirou isso?",
        true,
        false,
    );
    assert!(resumed.contains("[Contexto da thread]"));
    assert!(resumed.contains("[Atualizações recentes de outros agentes na thread]"));
    assert!(!resumed.contains("[Resumo compacto do histórico anterior]"));
}

#[test]
fn resume_delivers_full_unseen_other_agent_messages_without_140_char_truncation() {
    let long_report = format!(
        "ESTADO: PRONTO\n\n**1. Papéis**\n{}\n\n**4. Maestri -> Vokia**\n- Fim completo do relatório.",
        "- Planejador: lê o código e planeja etapas.\n".repeat(40)
    );
    let history = vec![
        EphemeralMessage {
            id: 1,
            room_id: "r1".into(),
            from_agent: "argo".into(),
            to_agent: "user".into(),
            text: "Mensagem antiga já vista antes da fala do Ember.".into(),
            activity: None,
            usage: None,
            created_at: 1,
        },
        EphemeralMessage {
            id: 2,
            room_id: "r1".into(),
            from_agent: "ember".into(),
            to_agent: "argo".into(),
            text: "Leia .maestri/roles e devolva o resumo.".into(),
            activity: None,
            usage: None,
            created_at: 2,
        },
        EphemeralMessage {
            id: 3,
            room_id: "r1".into(),
            from_agent: "argo".into(),
            to_agent: "user".into(),
            text: long_report.clone(),
            activity: None,
            usage: None,
            created_at: 3,
        },
    ];

    let resumed = build_consistent_prompt(
        "Agente ativo nesta thread: Ember (id: ember)",
        &history,
        "ember",
        "Usuário",
        "pode configurar",
        true,
        false,
    );

    assert!(resumed.contains("[Atualizações recentes de outros agentes na thread]"));
    assert!(resumed.contains("**4. Maestri -> Vokia**\n- Fim completo do relatório."));
    assert!(!resumed.contains("Mensagem antiga já vista antes da fala do Ember."));
}

#[test]
fn resume_omits_other_agent_section_when_no_new_messages_since_last_self_turn() {
    let history = vec![
        EphemeralMessage {
            id: 1,
            room_id: "r1".into(),
            from_agent: "argo".into(),
            to_agent: "user".into(),
            text: "Relatório já processado.".into(),
            activity: None,
            usage: None,
            created_at: 1,
        },
        EphemeralMessage {
            id: 2,
            room_id: "r1".into(),
            from_agent: "ember".into(),
            to_agent: "user".into(),
            text: "Configuração concluída.".into(),
            activity: None,
            usage: None,
            created_at: 2,
        },
    ];

    let resumed = build_consistent_prompt(
        "Agente ativo nesta thread: Ember (id: ember)",
        &history,
        "ember",
        "Usuário",
        "obrigado",
        true,
        false,
    );

    assert!(!resumed.contains("[Atualizações recentes de outros agentes na thread]"));
}

#[test]
fn resume_respects_safety_cap_for_huge_other_agent_messages() {
    let huge = "a".repeat(20_000);
    let history = vec![
        EphemeralMessage {
            id: 1,
            room_id: "r1".into(),
            from_agent: "ember".into(),
            to_agent: "argo".into(),
            text: "Pesquise.".into(),
            activity: None,
            usage: None,
            created_at: 1,
        },
        EphemeralMessage {
            id: 2,
            room_id: "r1".into(),
            from_agent: "argo".into(),
            to_agent: "user".into(),
            text: huge,
            activity: None,
            usage: None,
            created_at: 2,
        },
    ];

    let resumed = build_consistent_prompt(
        "Agente ativo nesta thread: Ember (id: ember)",
        &history,
        "ember",
        "Usuário",
        "continue",
        true,
        false,
    );

    assert!(resumed.contains("\n…"));
    assert!(resumed.chars().count() < 15_000);
}
