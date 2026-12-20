use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use super::super::prompts::role;
use crate::agents::{Agent, Team};
use crate::mcp::{Delegation, DelegationIntent};
use crate::task::{Cache, Change, TaskDefinition, TaskKind};
use super::super::prompts::StepPrompts;
use super::turn::{Turn, feed_text, next_turn, resolve_delegations};
use crate::agents::AgentRegistry;
use crate::i18n::Locale;

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

const TOOLS_RULE_TEXT: &str =
    "Use Vokia tools to read and update the backlog, request user decisions and manage task variables.";
const DELEGATE_TOOL_TEXT: &str = "delegate (agent, what, why, task, done, returns";
const OLD_MARKERS: [&str; 6] = ["#card", "#decisao", "@<Name>", "$name", "@time", "+= item"];

fn with_team(check: impl FnOnce(&Team)) {
    let dir: PathBuf = std::env::temp_dir().join(format!(
        "vokia-mcp-cut-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&dir).expect("diretório temporário do time");
    let team = AgentRegistry::load(&dir)
        .team()
        .expect("o time padrão deveria carregar");
    check(&team);
    let _ = fs::remove_dir_all(&dir);
}

fn axiom_and_vexa() -> (Agent, Agent) {
    (Agent::argo(), Agent::from_stored("lumen").expect("agente"))
}

fn empty_definition(participant: Agent) -> TaskDefinition {
    TaskDefinition {
        kind: TaskKind::Demanda,
        nova_tarefa: true,
        objetivo: "teste".to_string(),
        criterion: String::new(),
        verify: false,
        participants: vec![participant],
        alternate: false,
        variables: Vec::new(),
        stop: None,
    }
}

#[test]
fn linha_de_marcador_antigo_na_resposta_do_agente_vira_texto_comum_inteiro() {
    let reply = "Registrando.\n#card criar Revisar|x\n#decisao pergunta|Posso?||\n$contagem = 3\n$lista += item\n@Lumen: revise isso\nPronto.";

    let feed = feed_text(reply, &[]);

    assert_eq!(feed.as_deref(), Some(reply));
}

#[test]
fn marcador_antigo_sozinho_tambem_aparece_e_nao_vira_variavel_aceita() {
    let reply = "$contagem = 3";

    assert_eq!(feed_text(reply, &[]).as_deref(), Some(reply));
}

#[test]
fn resposta_vazia_com_uma_variavel_aceita_pela_ferramenta_mostra_o_valor() {
    let accepted = [Change::Set {
        name: "contagem".to_string(),
        value: crate::task::VarValue::Number(3),
        share: false,
    }];

    assert_eq!(feed_text("", &accepted).as_deref(), Some("3"));
}

#[test]
fn regra_de_ferramentas_so_entra_no_papel_quando_ha_mcp() {
    with_team(|team| {
        let (argo, _) = axiom_and_vexa();
        let profile = team.profile(&argo).expect("perfil");

        let with = role(profile, None, &team.roster_line(), None, "contexto", crate::orchestrator::prompts::ToolPromptMode::Mcp, crate::mcp::ToolScope::Coordinator, None, Locale::EnUs);
        let without = role(profile, None, &team.roster_line(), None, "contexto", crate::orchestrator::prompts::ToolPromptMode::None, crate::mcp::ToolScope::Coordinator, None, Locale::EnUs);

        assert!(with.contains(TOOLS_RULE_TEXT), "{with}");
        assert!(with.contains(DELEGATE_TOOL_TEXT), "{with}");
        assert!(!with.contains("@Nome:"), "{with}");
        assert!(!without.contains(TOOLS_RULE_TEXT), "{without}");
        assert!(!without.contains("@Nome:"), "{without}");
    });
}

#[test]
fn papel_ensina_a_sintaxe_de_texto_so_sem_mcp() {
    with_team(|team| {
        let (argo, _) = axiom_and_vexa();
        let profile = team.profile(&argo).expect("perfil");

        let with = role(profile, None, &team.roster_line(), None, "contexto", crate::orchestrator::prompts::ToolPromptMode::Mcp, crate::mcp::ToolScope::Coordinator, None, Locale::EnUs);
        let without = role(profile, None, &team.roster_line(), None, "contexto", crate::orchestrator::prompts::ToolPromptMode::None, crate::mcp::ToolScope::Coordinator, None, Locale::EnUs);

        // `#decisao` fica só como saída de emergência quando request_decision não aparece nas ferramentas.
        for marker in OLD_MARKERS.iter().filter(|marker| **marker != "#decisao") {
            assert!(!with.contains(marker), "com MCP {marker}: {with}");
        }
        assert!(with.contains("If request_decision is missing from your tools"), "{with}");
        for marker in ["#card", "#decisao", "@<Name>"] {
            assert!(without.contains(marker), "sem MCP {marker}: {without}");
        }
    });
}

#[test]
fn prompt_do_passo_ensina_as_ferramentas_com_mcp_e_a_sintaxe_de_texto_sem_mcp() {
    let (argo, _) = axiom_and_vexa();
    let definition = empty_definition(argo.clone());
    let cache = Cache::default();

    let with = StepPrompts::build(&cache, &definition, &argo, "Faça", crate::orchestrator::prompts::ToolPromptMode::Mcp, None, Locale::EnUs);
    let without = StepPrompts::build(&cache, &definition, &argo, "Faça", crate::orchestrator::prompts::ToolPromptMode::None, None, Locale::EnUs);

    for prompt in [&with.opening, &with.follow_up, &with.minimal] {
        assert!(!prompt.contains("set_variable"), "sem variáveis, prompt MCP compacto: {prompt}");
        assert!(!prompt.contains("get_variables"), "sem variáveis, prompt MCP compacto: {prompt}");
        assert!(!prompt.contains("@Nome:"), "{prompt}");
        for marker in OLD_MARKERS {
            assert!(!prompt.contains(marker), "{marker}: {prompt}");
        }
    }
    for prompt in [&with.opening, &with.minimal] {
        assert!(prompt.contains(DELEGATE_TOOL_TEXT), "{prompt}");
    }
    assert!(!with.follow_up.contains(DELEGATE_TOOL_TEXT), "follow_up não repete as regras: {}", with.follow_up);
    assert_eq!(with.follow_up, "goal: teste
instruction: Faça", "follow_up traz só o pedido");
    for prompt in [&without.opening, &without.follow_up, &without.minimal] {
        assert!(!prompt.contains("set_variable"), "{prompt}");
        assert!(!prompt.contains("`$nome = valor`"), "sem variáveis, prompt textual compacto: {prompt}");
        assert!(!prompt.contains("compartilhadas por padrão"), "sem variáveis, prompt textual compacto: {prompt}");
    }
}

#[test]
fn next_turn_passa_a_vez_ao_agente_delegado_e_empilha_quem_pediu() {
    let (argo, lumen) = axiom_and_vexa();
    let definition = empty_definition(argo.clone());
    let turn = Turn::first(&definition, &argo, "Faça", Locale::PtBr);
    let delegation = (lumen.clone(), "Revise".to_string());

    let next = next_turn(&definition, &turn, "feed", Some(&delegation), Locale::PtBr)
        .expect("deveria haver próximo turno");

    assert_eq!(next.speaker, lumen);
    assert_eq!(next.base, "Revise");
    assert_eq!(next.requesters, [argo]);
}

#[test]
fn mencao_do_usuario_na_barra_chega_intacta_ao_primeiro_turno() {
    let (argo, _) = axiom_and_vexa();
    let definition = empty_definition(argo.clone());

    let turn = Turn::first(&definition, &argo, "@Lumen revise o login", Locale::PtBr);

    assert_eq!(turn.base, "Pedido do usuário: @Lumen revise o login");
    assert_eq!(turn.received, "@Lumen revise o login");
    let turn_en = Turn::first(&definition, &argo, "@Lumen fix login", Locale::EnUs);
    assert_eq!(turn_en.base, "User request: @Lumen fix login");
}

fn registered(agent: Agent, request: &str) -> Delegation {
    Delegation {
        agent,
        request: request.to_string(),
        intent: DelegationIntent::default(),
    }
}

#[test]
fn pedido_igual_pela_ferramenta_e_pelo_texto_conta_uma_delegacao_so() {
    let (_, lumen) = axiom_and_vexa();

    let merged = resolve_delegations(
        vec![registered(lumen.clone(), "Revise")],
        Some((lumen.clone(), "Revise".to_string())),
        false,
    );

    assert_eq!(merged.len(), 1);
    assert_eq!(merged[0].agent, lumen);
}

#[test]
fn se_ferramenta_e_texto_divergem_a_ferramenta_vale_e_o_texto_sozinho_tambem_delega() {
    let (argo, lumen) = axiom_and_vexa();
    let text = Some((argo.clone(), "Do texto".to_string()));

    let by_tool = resolve_delegations(vec![registered(lumen, "Da ferramenta")], text.clone(), false);
    let by_text = resolve_delegations(Vec::new(), text.clone(), false);
    let alternate = resolve_delegations(Vec::new(), text, true);

    assert_eq!(by_tool.len(), 1);
    assert_eq!(by_tool[0].request, "Da ferramenta");
    assert_eq!(by_text.len(), 1);
    assert_eq!(by_text[0].agent, argo);
    assert_eq!(by_text[0].request, "Do texto");
    assert!(alternate.is_empty());
}

#[test]
fn resposta_de_quem_foi_chamado_sem_delegacao_nao_gera_turno_de_volta() {
    let (argo, lumen) = axiom_and_vexa();
    let definition = empty_definition(argo.clone());
    let first = Turn::first(&definition, &argo, "Faça", Locale::PtBr);
    let delegation = (lumen.clone(), "Revise".to_string());
    let helper_turn = next_turn(&definition, &first, "feed", Some(&delegation), Locale::PtBr)
        .expect("deveria haver turno do colega");

    let back = next_turn(&definition, &helper_turn, "Entendi", None, Locale::PtBr);

    assert!(back.is_none());
}
