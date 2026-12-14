use serde_json::json;
use tauri::Manager;

use super::backlog_tests::world_with_default_llm as world;
use super::*;
use crate::agents::Agent;

const REGISTERED: &str = "Delegação registrada.";
const REPLACED: &str = "Delegação a Vexa atualizada: a anterior, do mesmo tipo e item nesta resposta, foi substituída.";
const LIMIT: &str = "Limite de 5 delegações com retorno por resposta atingido; avisos com notify true ainda cabem.";
const EMPTY_TASK: &str = "Informe o campo task da delegação: o que entregar, descrito como resultado.";
const TO_SELF: &str = "Você não pode delegar a si mesmo.";
const MAX_PER_REPLY: usize = 5;

fn agent(id: &str) -> Agent {
    Agent::from_stored(id).expect("agente")
}

// Pedido de trabalho com os campos obrigatórios do brief; os testes variam só o destino e a tarefa.
fn work(agent: &str, task: &str) -> serde_json::Value {
    json!({
        "agent": agent,
        "what": "Fazer a tarefa",
        "why": "O usuário pediu",
        "task": task,
        "done": "Entregue",
        "returns": "Devolva o resultado"
    })
}

fn with(mut arguments: serde_json::Value, extra: serde_json::Value) -> serde_json::Value {
    for (key, value) in extra.as_object().expect("objeto") {
        arguments[key] = value.clone();
    }
    arguments
}

// Aviso vai como texto simples; trabalho vai no brief, cuja <tarefa> é a primeira linha depois da tag.
// A tag abre linha própria: as instruções também citam <tarefa>, no meio do texto.
const TASK_TAG: &str = "\n<tarefa";

fn task_of(request: &str) -> &str {
    let Some(start) = request.find(TASK_TAG) else {
        return request;
    };
    let body = &request[start..];
    let body = &body[body.find(">\n").expect("tag da tarefa") + 2..];
    body.lines().next().unwrap_or_default()
}

fn requests(collected: &ExchangeOutcome) -> Vec<&str> {
    collected
        .delegations
        .iter()
        .map(|delegation| task_of(&delegation.request))
        .collect()
}

#[test]
fn delegate_registra_agente_e_pedido_no_slot_sem_bloquear() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);

    axiom.slot.begin(None, None, None);
    let outcome = world.call(
        &axiom,
        "delegate",
        work(" vexa ", " Revise o login "),
    );
    let collected = axiom.slot.end();

    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.starts_with(REGISTERED), "{}", outcome.text);
    assert_eq!(collected.delegations.len(), 1);
    assert_eq!(collected.delegations[0].agent, agent("vexa"));
    assert_eq!(task_of(&collected.delegations[0].request), "Revise o login");
}

#[test]
fn delegar_a_si_mesmo_e_recusado_e_nada_e_gravado() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);

    axiom.slot.begin(None, None, None);
    let outcome = world.call(
        &axiom,
        "delegate",
        work(&world.leader_name(), "Faça isso"),
    );

    assert!(outcome.is_error);
    assert_eq!(outcome.text, TO_SELF);
    assert!(axiom.slot.end().delegations.is_empty());
}

#[test]
fn agente_inexistente_e_recusado_e_a_frase_lista_os_colegas_sem_o_proprio_agente() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);

    axiom.slot.begin(None, None, None);
    let outcome = world.call(
        &axiom,
        "delegate",
        work("Fantasma", "Faça isso"),
    );

    assert!(outcome.is_error);
    assert!(
        outcome
            .text
            .starts_with("Não existe agente chamado Fantasma. Colegas: "),
        "{}",
        outcome.text
    );
    assert!(outcome.text.contains("Vexa"), "{}", outcome.text);
    assert!(
        !outcome.text.contains(&world.leader_name()),
        "{}",
        outcome.text
    );
    assert!(axiom.slot.end().delegations.is_empty());
}

#[test]
fn pedido_vazio_ou_em_branco_e_recusado() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);

    axiom.slot.begin(None, None, None);
    for request in ["", "   "] {
        let outcome = world.call(
            &axiom,
            "delegate",
            work("Vexa", request),
        );
        assert!(outcome.is_error);
        assert_eq!(outcome.text, EMPTY_TASK);
    }

    assert!(axiom.slot.end().delegations.is_empty());
}

#[test]
fn delegacao_igual_na_mesma_resposta_substitui_a_anterior() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);

    axiom.slot.begin(None, None, None);
    world.call(
        &axiom,
        "delegate",
        work("Vexa", "Primeiro"),
    );
    let second = world.call(
        &axiom,
        "delegate",
        work("Vexa", "Segundo"),
    );
    let collected = axiom.slot.end();

    assert!(!second.is_error, "{}", second.text);
    assert!(second.text.starts_with(REPLACED), "{}", second.text);
    assert_eq!(requests(&collected), vec!["Segundo"]);
}

#[test]
fn varias_delegacoes_na_mesma_resposta_ficam_registradas_com_contexto() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);
    let first_card = world.create(&axiom, "Lote 1");
    let second_card = world.create(&axiom, "Lote 2");

    axiom.slot.begin(None, None, None);
    world.call(
        &axiom,
        "delegate",
        json!({ "agent": "Ember", "task": "Começamos o item", "notify": true }),
    );
    world.call(
        &axiom,
        "delegate",
        with(work("Vexa", "Lote 1"), json!({ "item_id": first_card })),
    );
    let last = world.call(
        &axiom,
        "delegate",
        with(work("Vexa", "Lote 2"), json!({ "item_id": second_card })),
    );
    let collected = axiom.slot.end();

    assert!(!last.is_error, "{}", last.text);
    assert!(
        last.text.contains("Ember · geral · sem item · aviso, com retorno a você"),
        "{}",
        last.text
    );
    assert!(
        last.text.contains(&format!("Vexa · geral · {first_card} · pendente")),
        "{}",
        last.text
    );
    assert!(
        last.text.contains(&format!("Vexa · geral · {second_card} · pendente")),
        "{}",
        last.text
    );
    assert_eq!(collected.delegations.len(), 3);
    assert!(collected.delegations[0].intent.notify);
    assert_eq!(
        requests(&collected),
        vec!["Começamos o item", "Lote 1", "Lote 2"]
    );
}

#[test]
fn aviso_nao_ocupa_vaga_e_o_teto_recusa_a_delegacao_alem_de_cinco() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);
    let cards: Vec<String> = (1..=MAX_PER_REPLY + 1)
        .map(|n| world.create(&axiom, &format!("Card {n}")))
        .collect();

    axiom.slot.begin(None, None, None);
    world.call(
        &axiom,
        "delegate",
        json!({ "agent": "Ember", "task": "Aviso", "notify": true }),
    );
    for (index, card) in cards[..MAX_PER_REPLY].iter().enumerate() {
        let outcome = world.call(
            &axiom,
            "delegate",
            with(work("Vexa", "Faça"), json!({ "item_id": card })),
        );
        assert!(!outcome.is_error, "{}", outcome.text);
        let header = format!("Delegações nesta resposta ({} de {MAX_PER_REPLY} com retorno):", index + 1);
        assert!(outcome.text.contains(&header), "{}", outcome.text);
    }
    let refused = world.call(
        &axiom,
        "delegate",
        with(work("Vexa", "Faça"), json!({ "item_id": cards[MAX_PER_REPLY] })),
    );
    let collected = axiom.slot.end();

    assert!(refused.is_error);
    assert_eq!(refused.text, LIMIT);
    assert_eq!(collected.delegations.len(), 1 + MAX_PER_REPLY);
}

#[test]
fn em_ingles_o_retorno_mostra_o_contador_e_o_teto_explica_o_limite() {
    let world = world();
    world
        .db()
        .save_setting("app_language", "en-US")
        .expect("idioma do teste");
    let project = world.project("a");
    let axiom = world.leader(project);
    let cards: Vec<String> = (1..=MAX_PER_REPLY + 1)
        .map(|n| world.create(&axiom, &format!("Card {n}")))
        .collect();

    axiom.slot.begin(None, None, None);
    let notice = world.call(
        &axiom,
        "delegate",
        json!({ "agent": "Ember", "task": "Heads-up", "notify": true }),
    );
    let mut last = None;
    for card in &cards[..MAX_PER_REPLY] {
        last = Some(world.call(
            &axiom,
            "delegate",
            with(work("Vexa", "Do it"), json!({ "item_id": card })),
        ));
    }
    let refused = world.call(
        &axiom,
        "delegate",
        with(work("Vexa", "Do it"), json!({ "item_id": cards[MAX_PER_REPLY] })),
    );
    axiom.slot.end();

    assert!(notice.text.starts_with("Delegation registered."), "{}", notice.text);
    assert!(
        notice.text.contains("Delegations in this reply (0 of 5 with a return):"),
        "{}",
        notice.text
    );
    assert!(
        notice.text.contains("Ember · general · no item · notice, answer comes back to you"),
        "{}",
        notice.text
    );
    let last = last.expect("delegações");
    assert!(
        last.text.contains("Delegations in this reply (5 of 5 with a return):"),
        "{}",
        last.text
    );
    assert!(refused.is_error);
    assert_eq!(
        refused.text,
        "Limit of 5 delegations with a return per reply reached; notices with notify true still fit."
    );
}

#[test]
fn absorb_soma_tentativas_e_so_substitui_a_mesma_vaga() {
    let mut collected = ExchangeOutcome {
        delegations: vec![Delegation {
            agent: agent("vexa"),
            request: "Antiga".to_string(),
            intent: DelegationIntent::default(),
        }],
        ..ExchangeOutcome::default()
    };

    collected.absorb(ExchangeOutcome::default());
    assert_eq!(requests(&collected), vec!["Antiga"]);

    collected.absorb(ExchangeOutcome {
        delegations: vec![Delegation {
            agent: agent("vexa"),
            request: "Nova".to_string(),
            intent: DelegationIntent::default(),
        }],
        ..ExchangeOutcome::default()
    });
    assert_eq!(requests(&collected), vec!["Nova"]);

    // Outra tentativa que delega a outro agente não apaga a delegação já registrada.
    collected.absorb(ExchangeOutcome {
        delegations: vec![Delegation {
            agent: agent("ember"),
            request: "Outra".to_string(),
            intent: DelegationIntent::default(),
        }],
        ..ExchangeOutcome::default()
    });
    assert_eq!(requests(&collected), vec!["Nova", "Outra"]);
}

#[test]
fn em_ingles_os_erros_do_delegate_saem_em_ingles() {
    let world = world();
    world.db().save_setting("app_language", "en-US").expect("idioma do teste");
    let project = world.project("a");
    let axiom = world.leader(project);

    axiom.slot.begin(None, None, None);
    let unknown = world.call(&axiom, "delegate", work("Fantasma", "Faça"));
    let to_self = world.call(&axiom, "delegate", work(&world.leader_name(), "Faça"));
    let missing = world.call(&axiom, "delegate", with(work("Vexa", "Faça"), json!({ "item_id": "T999" })));
    axiom.slot.end();

    assert!(unknown.text.starts_with("There is no agent named Fantasma. Colleagues: "), "{}", unknown.text);
    assert_eq!(to_self.text, "You cannot delegate to yourself.");
    assert_eq!(missing.text, "Item T999 does not exist in this project's backlog.");
}

mod map_rules {
    use super::super::backlog_tests::World;
    use super::*;
    use crate::db::{LayerDraft, OrchestrationSettings, PlacementDraft, TeamDraft};

    const SEQUENTIAL: &str = "sincrona";
    const EVENT_NOT_ALLOWED: &str = "O evento testes_falharam não é permitido de Axiom para Vexa.";

    fn layer(world: &World, name: &str, kind: &str) -> String {
        world
            .db()
            .save_layer(&LayerDraft {
                id: None,
                name: name.to_string(),
                description: String::new(),
                kind: kind.to_string(),
                instructions: String::new(),
            })
            .expect("camada")
            .id
    }

    fn place(world: &World, team: &str, agent: &str, layer: &str) {
        world
            .db()
            .place_agent(&PlacementDraft {
                agent_id: agent.to_string(),
                team_id: team.to_string(),
                layer_id: layer.to_string(),
                instructions: String::new(),
                max_instances: 1,
                pos_x: None,
                pos_y: None,
                criteria: String::new(),
                max_worktrees: None,
            })
            .expect("posição");
    }

    // Axiom → Vexa é a única ligação, e só no evento plano_aprovado; Sentry não tem ligação de entrada.
    fn enforced_map(world: &World, sync_mode: &str) {
        let db = world.db();
        db.save_settings(&OrchestrationSettings {
            enforcement: "on".to_string(),
            ..OrchestrationSettings::default()
        })
        .expect("configuração");
        let team = db
            .save_team(&TeamDraft {
                id: None,
                name: "Time".to_string(),
                instructions: None,
            })
            .expect("time")
            .id;
        let lead = layer(world, "Liderança", "planejar");
        let build = layer(world, "Implementação", "implementar");
        let review = layer(world, "Revisão", "revisar");
        place(world, &team, "axiom", &lead);
        place(world, &team, "vexa", &build);
        place(world, &team, "sentry", &review);
        db.conn()
            .expect("conexão")
            .execute(
                "INSERT INTO orch_flow_edges (team_id, from_node, to_node, sync_mode, when_event, action, kind, position) \
                 VALUES (?1, 'axiom', 'vexa', ?2, 'plano_aprovado', 'delegar', 'implementar', 0)",
                rusqlite::params![team, sync_mode],
            )
            .expect("ligação");
    }

    #[test]
    fn ember_delegando_a_membro_e_orientado_a_pedir_o_repasse_ao_lider() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let ember = world.agent("ember", "Ember", project);

        ember.slot.begin(None, None, None);
        let refused = world.call(&ember, "delegate", work("Vexa", "Dê um oi"));
        let relayed = world.call(&ember, "delegate", work("Axiom", "Peça a Vexa que dê um oi"));
        let collected = ember.slot.end();

        assert!(refused.is_error);
        assert_eq!(
            refused.text,
            "Vexa não é líder de time. Delegue ao líder do time (Time (líder Axiom)) e peça na task que ele repasse o pedido a Vexa."
        );
        assert!(!relayed.is_error, "{}", relayed.text);
        assert_eq!(collected.delegations.len(), 1);
        assert_eq!(collected.delegations[0].agent, agent("axiom"));
    }

    #[test]
    fn destino_sem_regra_a_partir_da_camada_e_recusado_e_nada_e_gravado() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let axiom = world.leader(project);

        axiom.slot.begin(None, None, None);
        let outcome = world.call(
            &axiom,
            "delegate",
            work("Sentry", "Revise"),
        );
        let collected = axiom.slot.end();

        assert!(outcome.is_error);
        assert_eq!(
            outcome.text,
            "Sentry não é um destino permitido para Axiom. Destinos permitidos: Vexa."
        );
        assert!(collected.delegations.is_empty());
    }

    #[test]
    fn evento_fora_do_par_e_recusado_e_nada_e_gravado() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let axiom = world.leader(project);

        axiom.slot.begin(None, None, None);
        let outcome = world.call(
            &axiom,
            "delegate",
            with(work("Vexa", "Corrija"), json!({ "event": "testes_falharam" })),
        );
        let collected = axiom.slot.end();

        assert!(outcome.is_error);
        assert_eq!(outcome.text, EVENT_NOT_ALLOWED);
        assert!(collected.delegations.is_empty());
    }

    #[test]
    fn evento_do_par_e_aceito_e_a_delegacao_e_registrada() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let axiom = world.leader(project);

        axiom.slot.begin(None, None, None);
        let outcome = world.call(
            &axiom,
            "delegate",
            with(work("Vexa", "Implemente"), json!({ "event": "plano_aprovado" })),
        );
        let collected = axiom.slot.end();

        assert!(!outcome.is_error, "{}", outcome.text);
        assert_eq!(collected.delegations.len(), 1);
        assert_eq!(collected.delegations[0].agent, agent("vexa"));
        assert_eq!(task_of(&collected.delegations[0].request), "Implemente");
    }

    #[test]
    fn tipo_diferente_do_da_seta_e_recusado_e_nada_e_gravado() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let axiom = world.leader(project);

        axiom.slot.begin(None, None, None);
        let outcome = world.call(
            &axiom,
            "delegate",
            with(work("Vexa", "Teste"), json!({ "kind": "testar" })),
        );
        let collected = axiom.slot.end();

        assert!(outcome.is_error);
        assert_eq!(
            outcome.text,
            "O tipo testar não é o da seta de Axiom para Vexa: use implementar."
        );
        assert!(collected.delegations.is_empty());
    }

    #[test]
    fn segunda_delegacao_ao_mesmo_par_substitui_a_primeira() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let axiom = world.leader(project);

        axiom.slot.begin(None, None, None);
        world.call(
            &axiom,
            "delegate",
            work("Vexa", "Um"),
        );
        let second = world.call(
            &axiom,
            "delegate",
            work("Vexa", "Dois"),
        );
        let collected = axiom.slot.end();

        assert!(!second.is_error, "{}", second.text);
        assert!(second.text.starts_with(REPLACED), "{}", second.text);
        assert_eq!(requests(&collected), vec!["Dois"]);
    }

    #[test]
    fn item_de_outro_projeto_e_recusado_e_o_do_proprio_projeto_e_aceito() {
        let world = world();
        let mine = world.project("minha");
        let other = world.project("outra");
        enforced_map(&world, SEQUENTIAL);
        // Ids são sequenciais por projeto: o segundo card de "outra" não existe em "minha", que só terá um.
        let other_leader = world.leader(other);
        world.create(&other_leader, "Primeiro alheio");
        let foreign = world.create(&other_leader, "Card alheio");
        let own = world.create(&world.leader(mine), "Card meu");
        let axiom = world.leader(mine);

        axiom.slot.begin(None, None, None);
        let refused = world.call(
            &axiom,
            "delegate",
            with(work("Vexa", "Faça"), json!({ "item_id": foreign })),
        );
        let after_refusal = axiom.slot.end();
        axiom.slot.begin(None, None, None);
        let accepted = world.call(
            &axiom,
            "delegate",
            with(work("Vexa", "Faça"), json!({ "item_id": own })),
        );
        let collected = axiom.slot.end();

        assert!(refused.is_error);
        assert_eq!(
            refused.text,
            format!("O item {foreign} não existe no backlog deste projeto.")
        );
        assert!(after_refusal.delegations.is_empty());
        assert!(!accepted.is_error, "{}", accepted.text);
        assert_eq!(requests(&collected), vec!["Faça"]);
    }
}

#[test]
fn delegate_com_item_id_recusa_agente_sem_suporte_a_mcp_conforme_d2() {
    use crate::agents::{AgentDraft, AgentRegistry};
    use tauri::Manager;

    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);
    let card = world.create(&axiom, "Login");

    let registry = world.app.state::<AgentRegistry>();
    let providers = crate::providers::ProviderRegistry::seeded();

    for (cli, model, cmd) in [
        ("codex", "gpt-6-luna", "codex"),
        ("opencode", "openai/gpt-6-astra", "opencode"),
        ("antigravity", "gemini-4-hydrogen-medium", "agy"),
    ] {
        let draft = AgentDraft {
            name: "Vexa".to_string(),
            role: "Frontend Developer".to_string(),
            avatar: "lume".to_string(),
            cli: cli.to_string(),
            model: model.to_string(),
            model_tier: None,
            reasoning_effort: None,
            command: cmd.to_string(),
            follow_default_llm: false,
            fallback: Vec::new(),
            ..Default::default()
        };
        registry
            .update(&agent("vexa"), &draft, &providers)
            .expect("update vexa");

        // 1. Com item_id (delegação de card) -> MCP-1: provedores com MCP nativo ou Vokia CLI aceitam delegação de card
        axiom.slot.begin(None, None, None);
        let outcome_card = world.call(
            &axiom,
            "delegate",
            with(work("Vexa", "Faça o card"), json!({ "item_id": card })),
        );
        let after = axiom.slot.end();
        assert!(!outcome_card.is_error, "deveria aceitar delegação de card para {cli}: {}", outcome_card.text);
        assert!(outcome_card.text.starts_with(REGISTERED), "{}", outcome_card.text);
        assert_eq!(requests(&after), vec!["Faça o card"]);

        // 2. Sem item_id (conversa pura de texto) -> DEVE ACEITAR
        axiom.slot.begin(None, None, None);
        let outcome_text = world.call(
            &axiom,
            "delegate",
            work("Vexa", "Responda em texto"),
        );
        let after_text = axiom.slot.end();
        assert!(!outcome_text.is_error, "deveria aceitar texto para {cli}: {}", outcome_text.text);
        assert!(outcome_text.text.starts_with(REGISTERED), "{}", outcome_text.text);
        assert_eq!(requests(&after_text), vec!["Responda em texto"]);
    }
}

#[test]
fn delegate_leva_ping_seconds_ao_slot_e_o_schema_publica_os_limites() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);

    axiom.slot.begin(None, None, None);
    let outcome = world.call(&axiom, "delegate", with(work("vexa", "Revise"), json!({ "ping_seconds": 45 })));
    let with_ping = axiom.slot.end();
    axiom.slot.begin(None, None, None);
    world.call(&axiom, "delegate", work("vexa", "Revise"));
    let without_ping = axiom.slot.end();

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(with_ping.delegations[0].intent.ping_seconds, Some(45));
    assert_eq!(without_ping.delegations[0].intent.ping_seconds, None);

    let definitions = crate::mcp::tools::definitions(crate::i18n::Locale::PtBr);
    let delegate = definitions.iter().find(|tool| tool["name"] == "delegate").expect("tool delegate");
    let ping = &delegate["inputSchema"]["properties"]["ping_seconds"];
    assert_eq!(ping["minimum"], 5);
    assert_eq!(ping["maximum"], 300);
    assert_eq!(delegate["inputSchema"]["properties"]["notify"]["type"], "boolean");
}

#[test]
fn delegacao_de_trabalho_chega_no_brief_com_papel_e_campo_obrigatorio_faltando_e_recusado() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);
    let card = world.create(&axiom, "Login");

    axiom.slot.begin(None, None, None);
    let accepted = world.call(
        &axiom,
        "delegate",
        with(work("Vexa", "Ajuste o login"), json!({ "item_id": card, "kind": "implementar" })),
    );
    let missing_returns = world.call(
        &axiom,
        "delegate",
        json!({ "agent": "Sentry", "what": "Revisar", "why": "Pedido", "task": "Revise", "done": "Ok" }),
    );
    let collected = axiom.slot.end();

    assert!(!accepted.is_error, "{}", accepted.text);
    assert!(missing_returns.is_error);
    assert!(missing_returns.text.starts_with("Informe o campo returns "), "{}", missing_returns.text);
    assert_eq!(collected.delegations.len(), 1);
    let request = &collected.delegations[0].request;
    assert!(request.starts_with("<papel>Você é Vexa"), "{request}");
    assert!(request.contains(&format!("<tarefa tipo=\"implementar\" card=\"{card}\">")), "{request}");
    assert!(request.contains("<retorno>Devolva o resultado</retorno>"), "{request}");
}

#[test]
fn delegate_aceita_o_id_interno_do_agente_alem_do_nome() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);
    let providers = world.app.state::<crate::providers::ProviderRegistry>();
    let lyra = world
        .app
        .state::<crate::agents::AgentRegistry>()
        .create(
            &crate::agents::AgentDraft {
                name: "Lyra".to_string(),
                role: "Dev".to_string(),
                avatar: "onix".to_string(),
                cli: "claude".to_string(),
                model: "sonnet".to_string(),
                command: "claude".to_string(),
                ..Default::default()
            },
            &providers,
        )
        .expect("agente criado");
    assert_ne!(lyra.id.as_str(), "lyra");

    axiom.slot.begin(None, None, None);
    let outcome = world.call(&axiom, "delegate", work(lyra.id.as_str(), "Revise a API"));
    let collected = axiom.slot.end();

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(collected.delegations.len(), 1);
    assert_eq!(collected.delegations[0].agent, lyra.id);
}

#[test]
fn delegate_com_request_do_schema_antigo_vira_task_e_mantem_o_brief_obrigatorio() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);

    axiom.slot.begin(None, None, None);
    let legacy_only = world.call(&axiom, "delegate", json!({ "agent": "Vexa", "request": "Revise o login" }));
    let mut legacy_brief = work("Vexa", "ignorado");
    legacy_brief.as_object_mut().unwrap().remove("task");
    legacy_brief["request"] = json!("Revise o login");
    let accepted = world.call(&axiom, "delegate", legacy_brief);
    let collected = axiom.slot.end();

    assert!(legacy_only.is_error);
    assert!(!legacy_only.text.starts_with("Argumentos inválidos"), "{}", legacy_only.text);
    assert!(!accepted.is_error, "{}", accepted.text);
    assert_eq!(requests(&collected), vec!["Revise o login"]);
}

fn channels_of(world: &super::backlog_tests::World, project: i64, scope: crate::db::HistoryScope) -> Vec<(String, Option<i64>)> {
    world
        .db()
        .load_history_page(project, &scope, None, 50)
        .expect("histórico")
        .events
        .into_iter()
        .filter_map(|entry| match entry.event {
            crate::events::VokiaEvent::Message { text, channel_id, .. } => Some((text, channel_id)),
            _ => None,
        })
        .collect()
}

#[test]
fn post_channel_message_no_geral_grava_no_canal_geral_e_nao_na_conversa_do_agente() {
    let world = world();
    let project = world.project("a");
    let vexa = world.agent("vexa", "Vexa", project);

    let posted = world.call(&vexa, "post_channel_message", json!({ "channel": "#geral", "text": "Oi!" }));
    assert!(!posted.is_error, "{}", posted.text);

    let general = channels_of(&world, project, crate::db::HistoryScope::General);
    assert_eq!(general, vec![("Oi!".to_string(), Some(0))], "o #geral é o canal 0");
    let direct = channels_of(&world, project, crate::db::HistoryScope::Agent("vexa".to_string()));
    assert!(direct.is_empty(), "a mensagem não pode cair na conversa direta: {direct:?}");
}

#[test]
fn delegate_com_tipo_invalido_ou_nao_objeto_detalha_o_campo_e_o_tipo_esperado() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);

    axiom.slot.begin(None, None, None);
    let wrong_type = world.call(
        &axiom,
        "delegate",
        with(work("Vexa", "Revise o login"), json!({ "ping_seconds": "30" })),
    );
    let non_object = world.call(&axiom, "delegate", json!(["invalido"]));
    assert!(axiom.slot.end().delegations.is_empty());

    assert!(wrong_type.is_error);
    assert!(
        wrong_type.text.contains("campo `ping_seconds` recebeu string, esperado integer"),
        "{}",
        wrong_type.text
    );
    assert!(non_object.is_error);
    assert!(
        non_object.text.contains("esperado objeto JSON (obrigatórios: agent, task)"),
        "{}",
        non_object.text
    );
}

#[test]
fn delegate_com_notify_true_exige_so_agent_e_task_enquanto_sem_notify_lista_campos_ausentes() {
    let world = world();
    let project = world.project("a");
    let axiom = world.leader(project);

    axiom.slot.begin(None, None, None);
    let without_notify = world.call(
        &axiom,
        "delegate",
        json!({ "agent": "Vexa", "task": "Verifique o card" }),
    );
    let with_notify = world.call(
        &axiom,
        "delegate",
        json!({ "agent": "Vexa", "task": "Verifique o card", "notify": true }),
    );
    let collected = axiom.slot.end();

    assert!(without_notify.is_error);
    assert!(
        without_notify.text.contains("Informe o campo what da delegação:")
            && without_notify.text.contains("Campos obrigatórios também ausentes: why, done, returns."),
        "{}",
        without_notify.text
    );
    assert!(!with_notify.is_error, "{}", with_notify.text);
    assert_eq!(collected.delegations.len(), 1);
    assert!(collected.delegations[0].intent.notify);
}

#[test]
fn card_solo_recusa_delegacao_de_implementacao_e_marca_revisao_como_observador() {
    let world = world();
    let project = world.project("solo-mode");
    let axiom = world.leader(project);
    let _vexa = world.agent("vexa", "Vexa", project);

    let created = world.call(
        &axiom,
        "create_card",
        json!({ "title": "Ajuste ponta a ponta", "description": "Fazer tudo direto." }),
    );
    assert!(!created.is_error, "{}", created.text);
    let card_id = world.cards(project)[0].id.clone();

    let updated = world.call(
        &axiom,
        "update_card",
        json!({ "id": card_id, "execution_style": "solo" }),
    );
    assert!(!updated.is_error, "{}", updated.text);

    let card_info = world.call(&axiom, "read_card", json!({ "id": card_id }));
    assert!(!card_info.is_error, "{}", card_info.text);
    assert!(
        card_info.text.contains("Modo de execução: Ponta a ponta"),
        "read_card deve expor o modo solo: {}",
        card_info.text
    );

    axiom.slot.begin(None, None, Some(&card_id));
    let blocked_impl = world.call(
        &axiom,
        "delegate",
        with(
            work("Vexa", "Implemente a tela"),
            json!({ "kind": "implementar", "item_id": card_id }),
        ),
    );
    assert!(blocked_impl.is_error, "implementar deve ser recusado em card solo");
    assert!(
        blocked_impl.text.contains("ponta a ponta"),
        "{}",
        blocked_impl.text
    );

    let observer_review = world.call(
        &axiom,
        "delegate",
        with(
            work("Vexa", "Dê uma opinião rápida sobre a abordagem"),
            json!({ "kind": "revisar", "item_id": card_id }),
        ),
    );
    let collected = axiom.slot.end();
    assert!(!observer_review.is_error, "{}", observer_review.text);
    assert_eq!(collected.delegations.len(), 1);
    assert!(
        collected.delegations[0]
            .request
            .contains("[Modo observador/revisor — card em execução ponta a ponta]"),
        "consulta de revisão deve carregar o banner de observador: {}",
        collected.delegations[0].request
    );
}

#[test]
fn backlog_set_responsible_aceita_execution_style_e_alias_camel_case() {
    let world = world();
    let project = world.project("solo-responsible");
    let axiom = world.leader(project);
    let _vexa = world.agent("vexa", "Vexa", project);

    let created = world.call(
        &axiom,
        "create_card",
        json!({ "title": "Tarefa solo via responsavel" }),
    );
    assert!(!created.is_error, "{}", created.text);
    let card_id = world.cards(project)[0].id.clone();

    let assigned = world.call(
        &axiom,
        "backlog_set_responsible",
        json!({ "item_id": card_id, "agent": "vexa", "executionStyle": "solo" }),
    );
    assert!(!assigned.is_error, "{}", assigned.text);
    let item = world.cards(project).into_iter().find(|i| i.id == card_id).unwrap();
    assert_eq!(item.who, "vexa");
    assert_eq!(item.execution_style.as_deref(), Some("solo"));
}

#[test]
fn sem_llm_escolhido_pelo_usuario_a_delegacao_de_card_pede_a_escolha_do_provedor() {
    let world = super::backlog_tests::world();
    let project = world.project("a");
    let axiom = world.leader(project);
    let card = world.create(&axiom, "Card sem provedor");

    axiom.slot.begin(None, None, None);
    let refused = world.call(
        &axiom,
        "delegate",
        with(work("Vexa", "Implemente"), json!({ "item_id": card })),
    );
    assert!(refused.is_error);
    assert!(refused.text.contains("não tem provedor configurado"), "{}", refused.text);
    assert!(axiom.slot.end().delegations.is_empty());

    let target = crate::orchestrator::fallback::LlmTarget {
        cli: "claude".to_string(),
        model_tier: None,
        model: None,
        reasoning_effort: None,
    };
    world
        .db()
        .save_setting(crate::db::SETTING_ACTIVE_LLM, &serde_json::to_string(&target).unwrap())
        .unwrap();
    axiom.slot.begin(None, None, None);
    let accepted = world.call(
        &axiom,
        "delegate",
        with(work("Vexa", "Implemente"), json!({ "item_id": card })),
    );
    assert!(!accepted.is_error, "{}", accepted.text);
    assert_eq!(axiom.slot.end().delegations.len(), 1);
}

