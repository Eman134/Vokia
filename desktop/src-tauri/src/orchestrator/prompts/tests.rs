use super::super::project_context::ProjectChoices;
use super::maestro::{
    MAESTRO_APP_COMMANDS_MCP, MAESTRO_APP_COMMANDS_VOKIA_CLI, MAESTRO_INSTRUCTIONS_AUTO_TRIAGE,
    MAESTRO_INSTRUCTIONS_MANUAL_TRIAGE, MAESTRO_TEAM_RULE_AUTO_TRIAGE,
    MAESTRO_TEAM_RULE_MANUAL_TRIAGE,
};
use super::role::{
    ADMIN_TOOLS_RULE, COORDINATION_RULE, COORDINATION_RULE_VOKIA_CLI, ROLE_INSTRUCTIONS_LABEL,
    DELIVERABLE_LOCATION_RULE, PROTOTYPE_COMMANDS_RULE, PUBLIC_NAMES_RULE, ROLE_SOURCE_RULE, TOOLS_RULE, TOOLS_RULE_VOKIA_CLI,
};
use super::step::describe_variable;
use super::*;
use crate::agents::Agent;
use crate::agents::{AgentProfile, AgentRegistry, Team};
use crate::i18n::Locale;
use crate::mcp::ToolScope;
use crate::mcp::MAX_DELEGATIONS_PER_REPLY;
use crate::orchestration::snapshot::LayerContext;
use crate::plan_proposal::plan_protocol_hint;
use crate::task::Scope;

fn with_test_context(check: impl FnOnce(&Team, &AgentProfile)) {
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-prompts-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::create_dir_all(&dir);
    let team = AgentRegistry::load(&dir).team().expect("team padrão");
    let profile = team.profiles().first().expect("profile").clone();
    check(&team, &profile);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn regra_de_administracao_contem_orientacao_mcp_para_app_commands() {
    for locale in [Locale::PtBr, Locale::EnUs] {
        let admin = ADMIN_TOOLS_RULE.get(locale);
        assert!(admin.contains("app_commands_list"));
        assert!(admin.contains("app_command_call"));
        assert!(!TOOLS_RULE.get(locale).contains("app_command"));
    }
    assert!(ADMIN_TOOLS_RULE
        .get(Locale::EnUs)
        .contains("optionally filtered by domain"));
    assert!(ADMIN_TOOLS_RULE
        .get(Locale::PtBr)
        .contains("opcionalmente filtrado por domain"));
}

#[test]
fn tools_rule_vokia_cli_contem_orientacao_cli_para_commands() {
    for locale in [Locale::PtBr, Locale::EnUs] {
        let rule = TOOLS_RULE_VOKIA_CLI.get(locale);
        assert!(rule.contains("vokia-cli commands [--domain <dom>]"));
        assert!(rule.contains("vokia-cli cmd <command> --json <obj>"));
    }
}

#[test]
fn maestro_role_inclui_orientacoes_conforme_tool_mode() {
    with_test_context(|team, _| {
        let choices = ProjectChoices {
            pinned: Some("projeto-a".to_string()),
            labels: vec!["projeto-a".to_string()],
        };

        // Modo MCP
        let prompt_mcp = maestro_role(
            "Base Ember.",
            &[],
            &choices,
            None,
            team,
            &[],
            ToolPromptMode::Mcp,
            false,
            Locale::EnUs,
        );
        assert!(prompt_mcp.contains(MAESTRO_APP_COMMANDS_MCP.get(Locale::EnUs)));
        assert!(prompt_mcp.contains("app_commands_list"));
        assert!(prompt_mcp.contains("app_command_call"));
        assert!(!prompt_mcp.contains(MAESTRO_APP_COMMANDS_VOKIA_CLI.get(Locale::EnUs)));

        // Modo VokiaCli
        let prompt_cli = maestro_role(
            "Base Ember.",
            &[],
            &choices,
            None,
            team,
            &[],
            ToolPromptMode::VokiaCli,
            false,
            Locale::EnUs,
        );
        assert!(prompt_cli.contains(MAESTRO_APP_COMMANDS_VOKIA_CLI.get(Locale::EnUs)));
        assert!(prompt_cli.contains("vokia-cli commands [--domain <dom>]"));
        assert!(prompt_cli.contains("vokia-cli cmd <command> --json <obj>"));
        assert!(!prompt_cli.contains(MAESTRO_APP_COMMANDS_MCP.get(Locale::EnUs)));

        // Modo None
        let prompt_none = maestro_role(
            "Base Ember.",
            &[],
            &choices,
            None,
            team,
            &[],
            ToolPromptMode::None,
            false,
            Locale::EnUs,
        );
        assert!(!prompt_none.contains(MAESTRO_APP_COMMANDS_MCP.get(Locale::EnUs)));
        assert!(!prompt_none.contains(MAESTRO_APP_COMMANDS_VOKIA_CLI.get(Locale::EnUs)));
    });
}

#[test]
fn tok3_catalogo_cli_e_step_prompt_sem_variaveis_ficam_compactos() {
    with_test_context(|team, _| {
        let choices = ProjectChoices {
            pinned: Some("projeto-a".to_string()),
            labels: vec!["projeto-a".to_string()],
        };
        let mcp = maestro_role(
            "Base Ember.",
            &[serde_json::json!({"name": "dummy_tool", "description": "desc"})],
            &choices,
            None,
            team,
            &[],
            ToolPromptMode::Mcp,
            false,
            Locale::EnUs,
        );
        assert!(!mcp.contains("Available commands:"));
        assert!(!mcp.contains("dummy_tool"));
        assert!(mcp.contains("app_commands_list"));

        let cli = maestro_role(
            "Base Ember.",
            &[],
            &choices,
            None,
            team,
            &[],
            ToolPromptMode::VokiaCli,
            false,
            Locale::EnUs,
        );
        assert!(cli.contains("Available commands:"));
        assert!(cli.contains("list_backlog"));
        assert!(cli.contains("vokia-cli tools"));
        assert!(cli.chars().count() < 2000);
    });

    let agent = Agent::ember();
    let cache = crate::task::Cache::default();
    let plain = crate::task::TaskDefinition {
        kind: crate::task::TaskKind::Conversa,
        nova_tarefa: true,
        objetivo: "Oi".to_string(),
        criterion: "Oi".to_string(),
        verify: false,
        participants: vec![agent.clone()],
        alternate: false,
        variables: Vec::new(),
        stop: None,
    };
    let prompt = StepPrompts::build(
        &cache,
        &plain,
        &agent,
        "Oi",
        ToolPromptMode::VokiaCli,
        None,
        Locale::EnUs,
    );
    assert!(!prompt.opening.contains("variables:"));
    assert!(!prompt.opening.contains("set_variable"));
    assert!(prompt.opening.contains("request: Oi"));
    assert_eq!(prompt.opening.matches("Oi").count(), 1);

    let with_vars = crate::task::TaskDefinition {
        kind: crate::task::TaskKind::Demanda,
        nova_tarefa: true,
        objetivo: "Contar até 10".to_string(),
        criterion: "Contar até 10".to_string(),
        verify: false,
        participants: vec![agent.clone()],
        alternate: true,
        variables: vec![crate::task::Variable::system(
            "contagem".to_string(),
            crate::task::VarValue::Number(0),
            crate::task::Rule::Increment,
        )],
        stop: None,
    };
    let prompt_with_vars = StepPrompts::build(
        &cache,
        &with_vars,
        &agent,
        "Comece a contagem",
        ToolPromptMode::Mcp,
        None,
        Locale::EnUs,
    );
    assert!(prompt_with_vars.opening.contains("variables:"));
    assert!(prompt_with_vars.opening.contains("set_variable"));
    assert!(prompt_with_vars.opening.contains("goal: Contar até 10"));
    assert!(prompt_with_vars
        .opening
        .contains("instruction: Comece a contagem"));

    let delegated = StepPrompts::build(
        &cache,
        &plain,
        &agent,
        "Argo pediu: explique o projeto",
        ToolPromptMode::None,
        None,
        Locale::EnUs,
    );
    assert!(delegated.opening.contains("goal: Oi"));
    assert!(delegated
        .opening
        .contains("instruction: Argo pediu: explique o projeto"));
}

#[test]
fn variavel_compacta_usa_escopo_curto_flag_ro_e_dois_pontos() {
    let team = |rule| {
        crate::task::Variable::system(
            "limite".to_string(),
            crate::task::VarValue::Number(20),
            rule,
        )
    };
    assert_eq!(
        describe_variable(&team(crate::task::Rule::ReadOnly)),
        "- limite (número, shared, ro): 20"
    );
    assert_eq!(
        describe_variable(&team(crate::task::Rule::Free)),
        "- limite (número, shared): 20"
    );

    let mut private = crate::task::Variable::system(
        "rascunho".to_string(),
        crate::task::VarValue::List(vec!["a".to_string(), "b".to_string()]),
        crate::task::Rule::Free,
    );
    private.scope = Scope::Private;
    assert_eq!(
        describe_variable(&private),
        "- rascunho (lista, priv): a, b"
    );
}

#[test]
fn step_prompt_com_variaveis_nao_usa_rotulos_antigos_e_traz_objetivo_uma_vez() {
    let agent = Agent::ember();
    let cache = crate::task::Cache::default();
    let definition = crate::task::TaskDefinition {
        kind: crate::task::TaskKind::Demanda,
        nova_tarefa: true,
        objetivo: "Contar".to_string(),
        criterion: "Contar".to_string(),
        verify: false,
        participants: vec![agent.clone()],
        alternate: false,
        variables: vec![crate::task::Variable::system(
            "contagem".to_string(),
            crate::task::VarValue::Number(0),
            crate::task::Rule::ReadOnly,
        )],
        stop: None,
    };
    let opening = StepPrompts::build(
        &cache,
        &definition,
        &agent,
        "Comece",
        ToolPromptMode::None,
        None,
        Locale::PtBr,
    )
    .opening;
    for legacy in [
        "Objetivo:",
        "Variáveis visíveis:",
        "Instrução:",
        "Pedido:",
        "somente leitura",
        "objetivo:",
        "instrucao:",
        "variaveis:",
    ] {
        assert!(
            !opening.contains(legacy),
            "{legacy} não deveria aparecer: {opening}"
        );
    }
    assert_eq!(opening.matches("goal: Contar").count(), 1);
}

#[test]
fn role_prompt_inclui_regras_de_ferramenta_conforme_tool_mode() {
    with_test_context(|_, profile| {
        // Modo MCP
        let role_mcp = role(
            profile,
            None,
            "Roster.",
            None,
            "Contexto.",
            ToolPromptMode::Mcp,
            ToolScope::Coordinator,
            None,
            Locale::EnUs,
        );
        assert!(role_mcp.contains("app_commands_list"));
        assert!(role_mcp.contains("app_command_call"));

        // Modo VokiaCli
        let role_cli = role(
            profile,
            None,
            "Roster.",
            None,
            "Contexto.",
            ToolPromptMode::VokiaCli,
            ToolScope::Coordinator,
            None,
            Locale::EnUs,
        );
        assert!(role_cli.contains("vokia-cli commands"));
        assert!(role_cli.contains("vokia-cli cmd"));

        // Modo None
        let role_none = role(
            profile,
            None,
            "Roster.",
            None,
            "Contexto.",
            ToolPromptMode::None,
            ToolScope::Coordinator,
            None,
            Locale::EnUs,
        );
        assert!(!role_none.contains("app_commands_list"));
        assert!(!role_none.contains("vokia-cli commands"));
    });
}

#[test]
fn maestro_e_role_orientam_triagem_com_decisao_e_plano_antes_da_implementacao() {
    with_test_context(|team, profile| {
        let choices = ProjectChoices {
            pinned: Some("projeto-a".to_string()),
            labels: vec!["projeto-a".to_string()],
        };
        let maestro_auto = maestro_role(
            "Base Ember.",
            &[],
            &choices,
            None,
            team,
            &[],
            ToolPromptMode::Mcp,
            true,
            Locale::EnUs,
        );
        assert!(maestro_auto.contains("triagem"));
        assert!(maestro_auto.contains("request_decision"));
        assert!(maestro_auto.contains("save_item_plan"));
        assert!(maestro_auto.contains(MAESTRO_INSTRUCTIONS_AUTO_TRIAGE.get(Locale::EnUs)));

        let maestro_manual = maestro_role(
            "Base Ember.",
            &[],
            &choices,
            None,
            team,
            &[],
            ToolPromptMode::Mcp,
            false,
            Locale::EnUs,
        );
        assert!(maestro_manual.contains("create_card"));
        assert!(maestro_manual.contains("without auto-delegating triage to the leader"));
        assert!(maestro_manual.contains(MAESTRO_INSTRUCTIONS_MANUAL_TRIAGE.get(Locale::EnUs)));

        assert!(MAESTRO_TEAM_RULE_AUTO_TRIAGE
            .get(Locale::EnUs)
            .contains("triagem"));
        assert!(MAESTRO_TEAM_RULE_AUTO_TRIAGE
            .get(Locale::EnUs)
            .contains("request_decision"));
        assert!(MAESTRO_TEAM_RULE_AUTO_TRIAGE
            .get(Locale::EnUs)
            .contains("save_item_plan"));
        assert!(MAESTRO_TEAM_RULE_MANUAL_TRIAGE
            .get(Locale::EnUs)
            .contains("without auto-delegating triage"));
        assert!(MAESTRO_TEAM_RULE_MANUAL_TRIAGE
            .get(Locale::EnUs)
            .contains("unless the user explicitly asks for triage"));

        let role_mcp = role(
            profile,
            None,
            "Roster.",
            None,
            "Contexto.",
            ToolPromptMode::Mcp,
            ToolScope::Coordinator,
            None,
            Locale::EnUs,
        );
        assert!(role_mcp.contains("triagem"));
        assert!(role_mcp.contains("request_decision"));
        assert!(role_mcp.contains("save_item_plan"));
        assert!(role_mcp.contains(plan_protocol_hint(Locale::EnUs)));

        let role_cli = role(
            profile,
            None,
            "Roster.",
            None,
            "Contexto.",
            ToolPromptMode::VokiaCli,
            ToolScope::Coordinator,
            None,
            Locale::EnUs,
        );
        assert!(role_cli.contains("triagem"));
        assert!(role_cli.contains("request-decision"));
        assert!(role_cli.contains("save_item_plan"));
        assert!(role_cli.contains(plan_protocol_hint(Locale::EnUs)));
    });
}

#[test]
fn worker_nao_ve_orientacao_de_ferramentas_que_nao_recebe() {
    with_test_context(|_, profile| {
        let worker = role(
            profile,
            None,
            "Roster.",
            None,
            "Contexto.",
            ToolPromptMode::Mcp,
            ToolScope::Worker,
            None,
            Locale::EnUs,
        );
        assert!(!worker.contains(ADMIN_TOOLS_RULE.get(Locale::EnUs)), "{worker}");
        assert!(worker.contains(PROTOTYPE_COMMANDS_RULE.get(Locale::EnUs)), "{worker}");
        assert!(worker.contains("delegate"));
        assert!(worker.contains(TOOLS_RULE.get(Locale::EnUs)));
        assert!(
            !worker.contains(COORDINATION_RULE.get(Locale::EnUs)),
            "{worker}"
        );
        assert!(
            !worker.contains(plan_protocol_hint(Locale::EnUs)),
            "{worker}"
        );
        assert!(!worker.contains("Fibonacci"), "{worker}");
        let worker_cli = role(
            profile,
            None,
            "Roster.",
            None,
            "Contexto.",
            ToolPromptMode::VokiaCli,
            ToolScope::Worker,
            None,
            Locale::EnUs,
        );
        assert!(
            !worker_cli.contains(COORDINATION_RULE_VOKIA_CLI.get(Locale::EnUs)),
            "{worker_cli}"
        );
        assert!(!worker_cli.contains("--request"), "{worker_cli}");

        let coordinator = role(
            profile,
            None,
            "Roster.",
            None,
            "Contexto.",
            ToolPromptMode::Mcp,
            ToolScope::Coordinator,
            None,
            Locale::EnUs,
        );
        assert!(coordinator.contains(ADMIN_TOOLS_RULE.get(Locale::EnUs)));
    });
}

#[test]
fn prompt_da_gitta_traz_o_papel_registrado_entre_identidade_e_camada() {
    use crate::roles::{RoleDraft, RoleRegistry};

    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-prompts-gitta-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).expect("diretório temporário");
    let agents = AgentRegistry::load(&dir);
    let roles = RoleRegistry::load(&dir, &agents);
    roles
        .create(&RoleDraft {
            name: "Git & GitHub Specialist".to_string(),
            description: "Cuida do histórico e do fluxo de PRs.".to_string(),
            instructions:
                "Condição de fim: a branch foi integrada. Fim de task: remova worktree e branch."
                    .to_string(),
        })
        .expect("papel criado");

    let mut gitta = agents.team().expect("team padrão").profiles()[0].clone();
    gitta.name = "Gitta".to_string();
    gitta.role = "Git & GitHub Specialist".to_string();
    gitta.extra_instructions = "Extra da Gitta.".to_string();
    let layer = LayerContext {
        layer_name: "Entrega".to_string(),
        layer_instructions: "Regra da camada.".to_string(),
        agent_instructions: "Regra do agente.".to_string(),
        agent_criteria: String::new(),
        map_rules: None,
    };
    let registered = roles
        .of_profile(&gitta)
        .expect("leitura")
        .expect("papel registrado");

    for mode in [
        ToolPromptMode::Mcp,
        ToolPromptMode::VokiaCli,
        ToolPromptMode::None,
    ] {
        let prompt = role(
            &gitta,
            Some(&registered),
            "Roster.",
            Some(&layer),
            "Contexto.",
            mode,
            ToolScope::Coordinator,
            None,
            Locale::EnUs,
        );
        let positions: Vec<usize> = [
            "You are Gitta, Git & GitHub Specialist.",
            "Condição de fim",
            "Fim de task",
            "Regra da camada.",
            "Regra do agente.",
            "Extra da Gitta.",
        ]
        .iter()
        .map(|marker| {
            prompt
                .find(marker)
                .unwrap_or_else(|| panic!("{marker} ausente: {prompt}"))
        })
        .collect();
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "ordem {positions:?}: {prompt}"
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

fn role_with(description: &str, instructions: &str) -> crate::roles::Role {
    crate::roles::Role {
        id: "role-teste".to_string(),
        name: "Papel de teste".to_string(),
        description: description.to_string(),
        instructions: instructions.to_string(),
    }
}

#[test]
fn papel_sem_texto_ou_ausente_nao_muda_o_prompt() {
    with_test_context(|_, profile| {
        for mode in [
            ToolPromptMode::Mcp,
            ToolPromptMode::VokiaCli,
            ToolPromptMode::None,
        ] {
            let baseline = role(
                profile,
                None,
                "Roster.",
                None,
                "Contexto.",
                mode,
                ToolScope::Coordinator,
                None,
                Locale::EnUs,
            );
            let empty = role_with("  ", "\n");
            let with_empty = role(
                profile,
                Some(&empty),
                "Roster.",
                None,
                "Contexto.",
                mode,
                ToolScope::Coordinator,
                None,
                Locale::EnUs,
            );
            assert_eq!(baseline, with_empty);
            assert!(!baseline.contains(ROLE_INSTRUCTIONS_LABEL.get(Locale::EnUs)));
        }
    });
}

fn card_prompt_fixture() -> (crate::task::Cache, crate::task::TaskDefinition, Agent) {
    let agent = Agent::argo();
    let definition = crate::task::TaskDefinition {
        kind: crate::task::TaskKind::Demanda,
        nova_tarefa: true,
        objetivo: "Implementar".to_string(),
        criterion: String::new(),
        verify: false,
        participants: vec![agent.clone()],
        alternate: false,
        variables: Vec::new(),
        stop: None,
    };
    (crate::task::Cache::default(), definition, agent)
}

#[test]
fn card_da_troca_vai_na_abertura_e_na_recuperacao_mas_nao_no_seguimento() {
    let (cache, definition, agent) = card_prompt_fixture();
    let card = "Card VOK-1: Login\nCritério desta etapa: plano-VOK-1 c2";

    let with_card = StepPrompts::build(
        &cache,
        &definition,
        &agent,
        "Siga",
        ToolPromptMode::Mcp,
        Some(card),
        Locale::EnUs,
    );
    assert!(with_card.opening.contains(card), "{}", with_card.opening);
    assert!(with_card.minimal.contains(card), "{}", with_card.minimal);
    assert!(
        !with_card.follow_up.contains(card),
        "{}",
        with_card.follow_up
    );

    let without = StepPrompts::build(
        &cache,
        &definition,
        &agent,
        "Siga",
        ToolPromptMode::Mcp,
        None,
        Locale::EnUs,
    );
    assert!(!without.opening.contains("card:"));
}

#[test]
fn follow_up_carrega_o_ponteiro_do_card_atual_e_a_abertura_nao_o_repete() {
    let (cache, definition, agent) = card_prompt_fixture();
    let pointer = "Current card: T18 — Compact";
    let prompts = StepPrompts::build(
        &cache, &definition, &agent, "Siga", ToolPromptMode::Mcp, Some("Card T18: Compact"), Locale::EnUs,
    )
    .with_current_card(Some(pointer));
    assert!(prompts.follow_up.starts_with(pointer), "{}", prompts.follow_up);
    assert!(!prompts.opening.contains(pointer), "{}", prompts.opening);
    assert!(!prompts.minimal.contains(pointer), "{}", prompts.minimal);

    let without_item = StepPrompts::build(
        &cache, &definition, &agent, "Siga", ToolPromptMode::Mcp, None, Locale::EnUs,
    )
    .with_current_card(None);
    assert!(!without_item.follow_up.contains("Current card"), "{}", without_item.follow_up);
}

#[test]
fn regra_de_onde_criar_entregavel_vale_em_todos_os_modos_e_escopos() {
    with_test_context(|_, profile| {
        for mode in [
            ToolPromptMode::Mcp,
            ToolPromptMode::VokiaCli,
            ToolPromptMode::None,
        ] {
            for scope in [ToolScope::Coordinator, ToolScope::Worker] {
                let prompt = role(
                    profile, None, "Roster.", None, "Contexto.", mode, scope, None, Locale::EnUs,
                );
                for rule in [DELIVERABLE_LOCATION_RULE, PUBLIC_NAMES_RULE] {
                    assert!(prompt.contains(rule.get(Locale::EnUs)), "{prompt}");
                }
            }
        }
    });
}

#[test]
fn regra_de_fonte_do_papel_vale_nos_tres_modos_de_ferramenta() {
    with_test_context(|_, profile| {
        for mode in [
            ToolPromptMode::Mcp,
            ToolPromptMode::VokiaCli,
            ToolPromptMode::None,
        ] {
            let prompt = role(
                profile,
                None,
                "Roster.",
                None,
                "Contexto.",
                mode,
                ToolScope::Coordinator,
                None,
                Locale::EnUs,
            );
            assert!(
                prompt.contains(ROLE_SOURCE_RULE.get(Locale::EnUs)),
                "{prompt}"
            );
            assert!(prompt.contains("role_list"));
        }
    });
}

#[test]
fn instrucao_longa_do_papel_entra_inteira_no_prompt() {
    with_test_context(|_, profile| {
        let long = format!("{}FIM-DA-INSTRUCAO", "regra ".repeat(700));
        assert!(long.len() > 4000);
        let registered = role_with("Descrição.", &long);
        let prompt = role(
            profile,
            Some(&registered),
            "Roster.",
            None,
            "Contexto.",
            ToolPromptMode::Mcp,
            ToolScope::Coordinator,
            None,
            Locale::EnUs,
        );
        assert!(prompt.contains(&long));
    });
}

#[test]
fn interpretador_recebe_secao_do_papel_e_a_regra_de_fonte() {
    with_test_context(|team, _| {
        let registered = role_with("Descrição do papel.", "Instrução do papel.");
        let prompt = interpreter_role(team, None, Some(&registered), Locale::EnUs);
        assert!(
            prompt.contains(&format!(
                "{} Papel de teste: Descrição do papel. Instrução do papel.",
                ROLE_INSTRUCTIONS_LABEL.get(Locale::EnUs)
            )),
            "{prompt}"
        );
        assert!(
            prompt.ends_with(ROLE_SOURCE_RULE.get(Locale::EnUs)),
            "{prompt}"
        );
    });
}

#[test]
fn interpretador_sem_papel_ou_com_papel_vazio_so_recebe_a_regra() {
    with_test_context(|team, _| {
        let empty = role_with(" ", "\n");
        for registered in [None, Some(&empty)] {
            let prompt = interpreter_role(team, None, registered, Locale::EnUs);
            assert!(
                !prompt.contains(ROLE_INSTRUCTIONS_LABEL.get(Locale::EnUs)),
                "{prompt}"
            );
            assert!(
                prompt.ends_with(ROLE_SOURCE_RULE.get(Locale::EnUs)),
                "{prompt}"
            );
        }
    });
}

#[test]
fn maestro_recebe_a_secao_do_papel_uma_unica_vez_via_base() {
    with_test_context(|team, profile| {
        let registered = role_with("Descrição do papel.", "Instrução única do papel.");
        let choices = ProjectChoices {
            pinned: None,
            labels: vec![],
        };
        for mode in [
            ToolPromptMode::Mcp,
            ToolPromptMode::VokiaCli,
            ToolPromptMode::None,
        ] {
            let base = role(
                profile,
                Some(&registered),
                "Roster.",
                None,
                "Contexto.",
                mode,
                ToolScope::Coordinator,
                None,
                Locale::EnUs,
            );
            let prompt = maestro_role(
                &base,
                &[],
                &choices,
                None,
                team,
                &[],
                mode,
                false,
                Locale::EnUs,
            );
            assert_eq!(
                prompt.matches("Instrução única do papel.").count(),
                1,
                "{prompt}"
            );
            assert_eq!(
                prompt
                    .matches(ROLE_INSTRUCTIONS_LABEL.get(Locale::EnUs))
                    .count(),
                1,
                "{prompt}"
            );
            assert!(
                prompt.contains(ROLE_SOURCE_RULE.get(Locale::EnUs)),
                "{prompt}"
            );
        }
    });
}

#[test]
fn prompts_diferenciam_citacao_de_nome_e_delegacao_explicita_ou_arroba() {
    with_test_context(|team, profile| {
        for mode in [
            ToolPromptMode::Mcp,
            ToolPromptMode::VokiaCli,
            ToolPromptMode::None,
        ] {
            let prompt = role(
                profile,
                None,
                "Roster.",
                None,
                "Contexto.",
                mode,
                ToolScope::Coordinator,
                None,
                Locale::EnUs,
            );
            assert!(prompt.contains("@"), "{prompt}");
            assert!(prompt.contains("mentioning the name"), "{prompt}");
        }
        let interp = interpreter_role(team, None, None, Locale::EnUs);
        assert!(interp.contains("@"), "{interp}");
        assert!(interp.contains("mentioning an agent's name"), "{interp}");
    });
}

#[test]
fn prompts_seguem_idioma_configurado_em_pt_br_e_en_us() {
    with_test_context(|team, profile| {
        let choices = ProjectChoices {
            pinned: Some("projeto-a".to_string()),
            labels: vec!["projeto-a".to_string()],
        };
        let role_pt = role(
            profile,
            None,
            "Elenco.",
            None,
            "Contexto.",
            ToolPromptMode::Mcp,
            ToolScope::Coordinator,
            None,
            Locale::PtBr,
        );
        let role_en = role(
            profile,
            None,
            "Roster.",
            None,
            "Context.",
            ToolPromptMode::Mcp,
            ToolScope::Coordinator,
            None,
            Locale::EnUs,
        );
        assert!(role_pt.contains(&format!(
            "<role>Você é {}, {}.</role>",
            profile.name, profile.role
        )));
        assert!(role_pt.contains("Você trabalha na pasta do projeto"));
        assert!(role_pt.contains("Formato da proposta: primeira linha #plano-pronto"));
        assert!(role_en.contains(&format!(
            "<role>You are {}, {}.</role>",
            profile.name, profile.role
        )));
        assert!(role_en.contains("You work inside the project folder"));
        assert!(role_en.contains("Proposal format: first line #plano-pronto"));

        let maestro_pt = maestro_role(
            &role_pt,
            &[],
            &choices,
            None,
            team,
            &[],
            ToolPromptMode::Mcp,
            true,
            Locale::PtBr,
        );
        let maestro_en = maestro_role(
            &role_en,
            &[],
            &choices,
            None,
            team,
            &[],
            ToolPromptMode::Mcp,
            true,
            Locale::EnUs,
        );
        assert!(maestro_pt.contains("Projeto fixado: projeto-a."));
        assert!(maestro_en.contains("Pinned project: projeto-a."));

        let interp_pt = interpreter_role(team, None, None, Locale::PtBr);
        let interp_en = interpreter_role(team, None, None, Locale::EnUs);
        assert!(interp_pt.contains("Você extrai uma definição de tarefa"));
        assert!(interp_pt.contains("Exemplos:"));
        assert!(interp_en.contains("You extract a task definition"));
        assert!(interp_en.contains("Examples:"));

        assert!(
            goal_verifier_role(Locale::PtBr).contains("Você verifica se um objetivo foi atingido")
        );
        assert!(goal_verifier_role(Locale::PtBr).contains("ATINGIDO"));
        assert!(goal_verifier_role(Locale::EnUs).contains("You check whether a goal was met"));
        assert!(goal_verifier_role(Locale::EnUs).contains("ATINGIDO"));

        let note_pt = channel_note("front", &["Lumen".to_string()], &[], Locale::PtBr);
        let note_en = channel_note("front", &["Lumen".to_string()], &[], Locale::EnUs);
        assert!(note_pt.contains("Mensagem enviada no canal #front (membros: Lumen)."));
        assert!(note_en.contains("Message sent in channel #front (members: Lumen)."));
        assert_eq!(
            general_channel_note(Locale::PtBr),
            "Mensagem enviada no canal #geral."
        );
        assert_eq!(
            general_channel_note(Locale::EnUs),
            "Message sent in channel #geral."
        );
    });
}

#[test]
fn follow_up_no_resume_omite_papel_instrucoes_card_e_conversa_mantendo_4w_e_tarefa() {
    let agent = Agent::ember();
    let mut cache = crate::task::Cache::default();
    let _ = cache.start_task(
        crate::task::ActiveTask {
            objetivo: "Implementar fluxo".to_string(),
            participants: vec![agent.clone()],
            long_request: None,
            outcome: None,
        },
        Vec::new(),
    );
    cache.push_conversation(vec!["Usuário: Mensagem anterior da conversa".to_string()]);
    let definition = crate::task::TaskDefinition {
        kind: crate::task::TaskKind::Demanda,
        nova_tarefa: true,
        objetivo: "Implementar fluxo".to_string(),
        criterion: String::new(),
        verify: false,
        participants: vec![agent.clone()],
        alternate: false,
        variables: Vec::new(),
        stop: None,
    };
    let brief = crate::orchestrator::delegation_brief::BriefFields {
        what: Some("Criar endpoint de login".to_string()),
        why: Some("Permitir autenticação".to_string()),
        where_: Some("src/auth.rs".to_string()),
        when: Some("Agora".to_string()),
        task: "Implementar POST /login".to_string(),
        done: Some("Testes passando".to_string()),
        limits: Some("Não alterar schema".to_string()),
        returns: Some("Devolva ao líder".to_string()),
    }
    .render("Você é Flint, Dev", Some("implementar"), Some("T9"));

    let prompts = StepPrompts::build(
        &cache,
        &definition,
        &agent,
        &brief,
        ToolPromptMode::Mcp,
        Some("Card T9: Login"),
        Locale::EnUs,
    );

    assert!(
        prompts.opening.contains("<papel>Você é Flint, Dev</papel>"),
        "{}",
        prompts.opening
    );
    assert!(
        prompts.opening.contains("card:\nCard T9: Login"),
        "{}",
        prompts.opening
    );
    assert!(
        prompts.opening.contains("conversation:"),
        "{}",
        prompts.opening
    );

    assert!(
        !prompts.follow_up.contains("<papel>"),
        "{}",
        prompts.follow_up
    );
    assert!(
        !prompts.follow_up.contains("<instrucoes>"),
        "{}",
        prompts.follow_up
    );
    assert!(
        !prompts.follow_up.contains("card:"),
        "{}",
        prompts.follow_up
    );
    assert!(
        !prompts.follow_up.contains("conversation:"),
        "{}",
        prompts.follow_up
    );
    assert!(
        !prompts.follow_up.contains("Mensagem anterior"),
        "{}",
        prompts.follow_up
    );
    assert!(
        prompts
            .follow_up
            .contains("<limites>Não alterar schema</limites>"),
        "{}",
        prompts.follow_up
    );
    assert!(prompts.follow_up.contains("<4w>"), "{}", prompts.follow_up);
    assert!(
        prompts.follow_up.contains("O quê: Criar endpoint de login"),
        "{}",
        prompts.follow_up
    );
    assert!(
        prompts
            .follow_up
            .contains("<tarefa tipo=\"implementar\" card=\"T9\">"),
        "{}",
        prompts.follow_up
    );
    assert!(
        prompts
            .follow_up
            .contains("<retorno>Devolva ao líder</retorno>"),
        "{}",
        prompts.follow_up
    );
}

#[test]
fn regra_de_delegacao_publica_o_mesmo_teto_que_a_tool_aplica() {
    with_test_context(|_, profile| {
        for (mode, scope) in [
            (ToolPromptMode::Mcp, ToolScope::Coordinator),
            (ToolPromptMode::Mcp, ToolScope::Worker),
            (ToolPromptMode::VokiaCli, ToolScope::Coordinator),
        ] {
            let en = role(
                profile,
                None,
                "Roster.",
                None,
                "Contexto.",
                mode,
                scope,
                None,
                Locale::EnUs,
            );
            let pt = role(
                profile,
                None,
                "Roster.",
                None,
                "Contexto.",
                mode,
                scope,
                None,
                Locale::PtBr,
            );
            let max = MAX_DELEGATIONS_PER_REPLY;
            assert!(
                en.contains(&format!(
                    "Up to {max} delegations with a return fit in one reply"
                )),
                "{en}"
            );
            assert!(
                pt.contains(&format!(
                    "Cabem até {max} delegações com retorno por resposta"
                )),
                "{pt}"
            );
            assert!(!en.contains("unlimited"), "{en}");
            assert!(!pt.contains("ilimitad"), "{pt}");
            assert!(!en.contains("{max}") && !pt.contains("{max}"));
        }
    });
}

#[test]
fn continuacao_do_objetivo_e_recusa_dizem_quantas_tentativas_restam() {
    assert_eq!(
        goal_continuation("falta o teste", "rode cargo test", 2, Locale::PtBr),
        "O verificador disse que o objetivo ainda não foi atingido: falta o teste. Próximo passo: rode cargo test. Verificações restantes antes de a tarefa parar: 2. Continue o pedido original."
    );
    assert_eq!(
        goal_continuation("missing test", "", 1, Locale::EnUs),
        "The verifier said the goal is not met yet: missing test. Checks left before the task stops: 1. Continue the original request."
    );
    assert_eq!(
        rejection_attempts_left(2, Locale::PtBr),
        "tentativas restantes antes de a tarefa parar sem avanço: 2"
    );
    assert_eq!(
        rejection_attempts_left(1, Locale::EnUs),
        "attempts left before the task stops for lack of progress: 1"
    );
}
