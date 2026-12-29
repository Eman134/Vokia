use serde_json::json;
use tauri::Manager;

use super::backlog_tests::world_with_default_llm as world;
use super::search_workspace_tests::vokia_cli_bin;
use super::support::run;
use super::*;
use crate::agents::Agent;

const REGISTERED: &str = "Delegação registrada.";
const REPLACED: &str = "Delegação a Lumen atualizada: a anterior, do mesmo tipo e item nesta resposta, foi substituída.";
const LIMIT: &str = "Limite de 5 delegações com retorno por resposta atingido; avisos com notify true ainda cabem.";
const EMPTY_TASK: &str = "Informe o campo task da delegação: o que entregar, descrito como resultado.";
const TO_SELF: &str = "Você não pode delegar a si mesmo.";
const MAX_PER_REPLY: usize = 5;
const CARD_SESSION_POST: &str = "Uma sessão de card não posta em canal. Responda na thread do card ou use delegate com notify: true.";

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
    let argo = world.leader(project);

    argo.slot.begin(None, None, None);
    let outcome = world.call(
        &argo,
        "delegate",
        work(" lumen ", " Revise o login "),
    );
    let collected = argo.slot.end();

    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.starts_with(REGISTERED), "{}", outcome.text);
    assert_eq!(collected.delegations.len(), 1);
    assert_eq!(collected.delegations[0].agent, agent("lumen"));
    assert_eq!(task_of(&collected.delegations[0].request), "Revise o login");
}

#[test]
fn delegar_a_si_mesmo_e_recusado_e_nada_e_gravado() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);

    argo.slot.begin(None, None, None);
    let outcome = world.call(
        &argo,
        "delegate",
        work(&world.leader_name(), "Faça isso"),
    );

    assert!(outcome.is_error);
    assert_eq!(outcome.text, TO_SELF);
    assert!(argo.slot.end().delegations.is_empty());
}

#[test]
fn agente_inexistente_e_recusado_e_a_frase_lista_os_colegas_sem_o_proprio_agente() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);

    argo.slot.begin(None, None, None);
    let outcome = world.call(
        &argo,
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
    assert!(outcome.text.contains("Lumen"), "{}", outcome.text);
    assert!(
        !outcome.text.contains(&world.leader_name()),
        "{}",
        outcome.text
    );
    assert!(argo.slot.end().delegations.is_empty());
}

#[test]
fn pedido_vazio_ou_em_branco_e_recusado() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);

    argo.slot.begin(None, None, None);
    for request in ["", "   "] {
        let outcome = world.call(
            &argo,
            "delegate",
            work("Lumen", request),
        );
        assert!(outcome.is_error);
        assert_eq!(outcome.text, EMPTY_TASK);
    }

    assert!(argo.slot.end().delegations.is_empty());
}

#[test]
fn delegacao_igual_na_mesma_resposta_substitui_a_anterior() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);

    argo.slot.begin(None, None, None);
    world.call(
        &argo,
        "delegate",
        work("Lumen", "Primeiro"),
    );
    let second = world.call(
        &argo,
        "delegate",
        work("Lumen", "Segundo"),
    );
    let collected = argo.slot.end();

    assert!(!second.is_error, "{}", second.text);
    assert!(second.text.starts_with(REPLACED), "{}", second.text);
    assert_eq!(requests(&collected), vec!["Segundo"]);
}

#[test]
fn varias_delegacoes_na_mesma_resposta_ficam_registradas_com_contexto() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);
    let first_card = world.create(&argo, "Lote 1");
    let second_card = world.create(&argo, "Lote 2");

    argo.slot.begin(None, None, None);
    world.call(
        &argo,
        "delegate",
        json!({ "agent": "Ember", "task": "Começamos o item", "notify": true }),
    );
    world.call(
        &argo,
        "delegate",
        with(work("Lumen", "Lote 1"), json!({ "item_id": first_card })),
    );
    let last = world.call(
        &argo,
        "delegate",
        with(work("Lumen", "Lote 2"), json!({ "item_id": second_card })),
    );
    let collected = argo.slot.end();

    assert!(!last.is_error, "{}", last.text);
    assert!(
        last.text.contains("Ember · geral · sem item · aviso, com retorno a você"),
        "{}",
        last.text
    );
    assert!(
        last.text.contains(&format!("Lumen · geral · {first_card} · pendente")),
        "{}",
        last.text
    );
    assert!(
        last.text.contains(&format!("Lumen · geral · {second_card} · pendente")),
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
    let argo = world.leader(project);
    let cards: Vec<String> = (1..=MAX_PER_REPLY + 1)
        .map(|n| world.create(&argo, &format!("Card {n}")))
        .collect();

    argo.slot.begin(None, None, None);
    world.call(
        &argo,
        "delegate",
        json!({ "agent": "Ember", "task": "Aviso", "notify": true }),
    );
    for (index, card) in cards[..MAX_PER_REPLY].iter().enumerate() {
        let outcome = world.call(
            &argo,
            "delegate",
            with(work("Lumen", "Faça"), json!({ "item_id": card })),
        );
        assert!(!outcome.is_error, "{}", outcome.text);
        let header = format!("Delegações nesta resposta ({} de {MAX_PER_REPLY} com retorno):", index + 1);
        assert!(outcome.text.contains(&header), "{}", outcome.text);
    }
    let refused = world.call(
        &argo,
        "delegate",
        with(work("Lumen", "Faça"), json!({ "item_id": cards[MAX_PER_REPLY] })),
    );
    let collected = argo.slot.end();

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
    let argo = world.leader(project);
    let cards: Vec<String> = (1..=MAX_PER_REPLY + 1)
        .map(|n| world.create(&argo, &format!("Card {n}")))
        .collect();

    argo.slot.begin(None, None, None);
    let notice = world.call(
        &argo,
        "delegate",
        json!({ "agent": "Ember", "task": "Heads-up", "notify": true }),
    );
    let mut last = None;
    for card in &cards[..MAX_PER_REPLY] {
        last = Some(world.call(
            &argo,
            "delegate",
            with(work("Lumen", "Do it"), json!({ "item_id": card })),
        ));
    }
    let refused = world.call(
        &argo,
        "delegate",
        with(work("Lumen", "Do it"), json!({ "item_id": cards[MAX_PER_REPLY] })),
    );
    argo.slot.end();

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
            agent: agent("lumen"),
            request: "Antiga".to_string(),
            intent: DelegationIntent::default(),
        }],
        ..ExchangeOutcome::default()
    };

    collected.absorb(ExchangeOutcome::default());
    assert_eq!(requests(&collected), vec!["Antiga"]);

    collected.absorb(ExchangeOutcome {
        delegations: vec![Delegation {
            agent: agent("lumen"),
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
    let argo = world.leader(project);

    argo.slot.begin(None, None, None);
    let unknown = world.call(&argo, "delegate", work("Fantasma", "Faça"));
    let to_self = world.call(&argo, "delegate", work(&world.leader_name(), "Faça"));
    let missing = world.call(&argo, "delegate", with(work("Lumen", "Faça"), json!({ "item_id": "T999" })));
    argo.slot.end();

    assert!(unknown.text.starts_with("There is no agent named Fantasma. Colleagues: "), "{}", unknown.text);
    assert_eq!(to_self.text, "You cannot delegate to yourself.");
    assert_eq!(missing.text, "Item T999 does not exist in this project's backlog.");
}

mod map_rules {
    use super::super::backlog_tests::World;
    use super::*;
    use crate::db::{LayerDraft, OrchestrationSettings, PlacementDraft, TeamDraft};

    const SEQUENTIAL: &str = "sincrona";
    const EVENT_NOT_ALLOWED: &str = "O evento testes_falharam não é permitido de Argo para Lumen.";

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

    // Argo → Lumen é a única ligação, e só no evento plano_aprovado; Vigil não tem ligação de entrada.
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
        place(world, &team, "argo", &lead);
        place(world, &team, "lumen", &build);
        place(world, &team, "vigil", &review);
        db.conn()
            .expect("conexão")
            .execute(
                "INSERT INTO orch_flow_edges (project_id, team_id, from_node, to_node, sync_mode, when_event, action, kind, position) \
                 SELECT project_id, id, 'argo', 'lumen', ?2, 'plano_aprovado', 'delegar', 'implementar', 0 \
                 FROM orch_teams WHERE id = ?1",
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
        let refused = world.call(&ember, "delegate", work("Lumen", "Dê um oi"));
        let relayed = world.call(&ember, "delegate", work("Argo", "Peça a Lumen que dê um oi"));
        let collected = ember.slot.end();

        assert!(refused.is_error);
        assert_eq!(
            refused.text,
            "Lumen não é líder de flow. Delegue ao líder do flow (Time (líder Argo)) e peça na task que ele repasse o pedido a Lumen."
        );
        assert!(!relayed.is_error, "{}", relayed.text);
        assert_eq!(collected.delegations.len(), 1);
        assert_eq!(collected.delegations[0].agent, agent("argo"));
    }

    #[test]
    fn ember_em_thread_avulsa_sem_card_delega_direto_a_especialista_mesmo_com_flow_ativo() {
        let world = world();
        let project = world.project("ephemeral-delegate");
        enforced_map(&world, SEQUENTIAL);
        let _lumen = world.agent("lumen", "Lumen", project);

        let draft: crate::db::NewEphemeralRoom =
            serde_json::from_value(json!({ "kind": "chat", "title": "Ajustes", "projectId": project }))
                .expect("rascunho");
        let room_id = world.db().create_ephemeral_room(&draft).expect("sala").id;

        for pid in [project, 0] {
            let ember_in_room = world.agent_in_room("ember", "Ember", pid, &room_id);
            ember_in_room.slot.begin(None, None, None);
            let outcome = world.call(
                &ember_in_room,
                "delegate",
                work("Lumen", "Ajuste o posicionamento do modal de uso"),
            );
            let collected = ember_in_room.slot.end();
            assert!(!outcome.is_error, "pid={pid}: {}", outcome.text);
            assert_eq!(collected.delegations.len(), 1);
            assert_eq!(collected.delegations[0].agent, agent("lumen"));
        }

        let ember_outside = world.agent("ember", "Ember", project);
        ember_outside.slot.begin(None, None, None);
        let refused = world.call(
            &ember_outside,
            "delegate",
            work("Lumen", "Ajuste o posicionamento do modal de uso"),
        );
        assert!(refused.is_error, "fora de thread avulsa deve exigir líder de flow");
        assert!(refused.text.contains("não é líder de flow"), "{}", refused.text);
        assert!(ember_outside.slot.end().delegations.is_empty());
    }

    #[test]
    fn ember_envia_a_todos_os_agentes_numa_so_chamada_sem_passar_pelo_lider() {
        for everyone in ["todos", " ALL "] {
            let world = world();
            let project = world.project("a");
            enforced_map(&world, SEQUENTIAL);
            for (name, avatar) in [("Orion", "onix"), ("Nova", "ambar")] {
                create_agent(&world, name, avatar);
            }
            let ember = world.agent("ember", "Ember", project);
            let expected: Vec<Agent> = team_of(&world)
                .ids()
                .filter(|id| **id != Agent::ember() && **id != Agent::advisor())
                .cloned()
                .collect();
            assert!(expected.len() > MAX_PER_REPLY, "o envio precisa passar do teto por resposta");

            ember.slot.begin(None, None, None);
            let outcome = world.call(&ember, "delegate", work(everyone, "Mande um oi ao usuário"));
            let collected = ember.slot.end();

            assert!(!outcome.is_error, "{}", outcome.text);
            assert!(
                outcome.text.starts_with(&format!("Pedido registrado para {} agentes: ", expected.len())),
                "{}",
                outcome.text
            );
            let reached: Vec<Agent> = collected.delegations.iter().map(|sent| sent.agent.clone()).collect();
            assert_eq!(reached, expected);
            assert!(requests(&collected).iter().all(|task| *task == "Mande um oi ao usuário"));
        }
    }

    #[test]
    fn envio_a_todos_pula_agente_pausado_e_avisa_quem_ficou_de_fora() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        world.db().set_agent_paused(project, agent("lumen"), true).expect("pausa");
        let ember = world.agent("ember", "Ember", project);

        ember.slot.begin(None, None, None);
        let outcome = world.call(&ember, "delegate", work("todos", "Mande um oi"));
        let collected = ember.slot.end();

        assert!(!outcome.is_error, "{}", outcome.text);
        assert!(outcome.text.contains("Não acionados (pausados ou sem provedor com ferramentas): Lumen."), "{}", outcome.text);
        assert!(collected.delegations.iter().all(|sent| sent.agent != agent("lumen")));
        assert!(!collected.delegations.is_empty());
    }

    #[test]
    fn so_o_ember_envia_a_todos_os_agentes() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let argo = world.agent("argo", "Argo", project);

        argo.slot.begin(None, None, None);
        let refused = world.call(&argo, "delegate", work("todos", "Mande um oi"));
        let collected = argo.slot.end();

        assert!(refused.is_error);
        assert_eq!(refused.text, "Só o Ember envia um pedido a todos os agentes. Delegue a um agente pelo nome.");
        assert!(collected.delegations.is_empty());
    }

    #[test]
    fn create_card_aceita_flow_e_o_nome_antigo_team() {
        for field in ["flow", "team"] {
            let world = world();
            let project = world.project("a");
            enforced_map(&world, SEQUENTIAL);
            let ember = world.agent("ember", "Ember", project);

            let refused = world.call(&ember, "create_card", json!({ "title": "Login", field: "Inexistente" }));
            let created = world.call(&ember, "create_card", json!({ "title": "Login", field: "Time" }));

            assert!(refused.is_error);
            assert!(refused.text.starts_with("Não existe o flow Inexistente. Flows: "), "{}", refused.text);
            assert!(!created.is_error, "{}", created.text);
        }
    }

    fn team_of(world: &World) -> crate::agents::Team {
        world
            .app
            .state::<crate::agents::AgentRegistry>()
            .team()
            .expect("agentes")
    }

    fn create_agent(world: &World, name: &str, avatar: &str) {
        let providers = world.app.state::<crate::providers::ProviderRegistry>();
        world
            .app
            .state::<crate::agents::AgentRegistry>()
            .create(
                &crate::agents::AgentDraft {
                    name: name.to_string(),
                    role: "Dev".to_string(),
                    avatar: avatar.to_string(),
                    cli: "claude".to_string(),
                    model: "sonnet".to_string(),
                    model_tier: Some(crate::providers::ModelTier::Intermediate),
                    command: "claude".to_string(),
                    ..Default::default()
                },
                &providers,
            )
            .expect("agente criado");
    }

    #[test]
    fn destino_sem_regra_a_partir_da_camada_e_recusado_e_nada_e_gravado() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let argo = world.leader(project);

        argo.slot.begin(None, None, None);
        let outcome = world.call(
            &argo,
            "delegate",
            work("Vigil", "Revise"),
        );
        let collected = argo.slot.end();

        assert!(outcome.is_error);
        assert_eq!(
            outcome.text,
            "Vigil não é um destino permitido para Argo. Destinos permitidos: Lumen."
        );
        assert!(collected.delegations.is_empty());
    }

    #[test]
    fn evento_fora_do_par_e_recusado_e_nada_e_gravado() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let argo = world.leader(project);

        argo.slot.begin(None, None, None);
        let outcome = world.call(
            &argo,
            "delegate",
            with(work("Lumen", "Corrija"), json!({ "event": "testes_falharam" })),
        );
        let collected = argo.slot.end();

        assert!(outcome.is_error);
        assert_eq!(outcome.text, EVENT_NOT_ALLOWED);
        assert!(collected.delegations.is_empty());
    }

    #[test]
    fn evento_do_par_e_aceito_e_a_delegacao_e_registrada() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let argo = world.leader(project);

        argo.slot.begin(None, None, None);
        let outcome = world.call(
            &argo,
            "delegate",
            with(work("Lumen", "Implemente"), json!({ "event": "plano_aprovado" })),
        );
        let collected = argo.slot.end();

        assert!(!outcome.is_error, "{}", outcome.text);
        assert_eq!(collected.delegations.len(), 1);
        assert_eq!(collected.delegations[0].agent, agent("lumen"));
        assert_eq!(task_of(&collected.delegations[0].request), "Implemente");
    }

    #[test]
    fn tipo_diferente_do_da_seta_e_recusado_e_nada_e_gravado() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let argo = world.leader(project);

        argo.slot.begin(None, None, None);
        let outcome = world.call(
            &argo,
            "delegate",
            with(work("Lumen", "Teste"), json!({ "kind": "testar" })),
        );
        let collected = argo.slot.end();

        assert!(outcome.is_error);
        assert_eq!(
            outcome.text,
            "O tipo testar não é o da seta de Argo para Lumen: use implementar."
        );
        assert!(collected.delegations.is_empty());
    }

    #[test]
    fn segunda_delegacao_ao_mesmo_par_substitui_a_primeira() {
        let world = world();
        let project = world.project("a");
        enforced_map(&world, SEQUENTIAL);
        let argo = world.leader(project);

        argo.slot.begin(None, None, None);
        world.call(
            &argo,
            "delegate",
            work("Lumen", "Um"),
        );
        let second = world.call(
            &argo,
            "delegate",
            work("Lumen", "Dois"),
        );
        let collected = argo.slot.end();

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
        let argo = world.leader(mine);

        argo.slot.begin(None, None, None);
        let refused = world.call(
            &argo,
            "delegate",
            with(work("Lumen", "Faça"), json!({ "item_id": foreign })),
        );
        let after_refusal = argo.slot.end();
        argo.slot.begin(None, None, None);
        let accepted = world.call(
            &argo,
            "delegate",
            with(work("Lumen", "Faça"), json!({ "item_id": own })),
        );
        let collected = argo.slot.end();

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
    let argo = world.leader(project);
    let card = world.create(&argo, "Login");

    let registry = world.app.state::<AgentRegistry>();
    let providers = crate::providers::ProviderRegistry::seeded();

    for (cli, model, cmd) in [
        ("codex", "gpt-6-luna", "codex"),
        ("opencode", "openai/gpt-6-astra", "opencode"),
        ("antigravity", "gemini-4-hydrogen-medium", "agy"),
    ] {
        let draft = AgentDraft {
            name: "Lumen".to_string(),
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
            .update(&agent("lumen"), &draft, &providers)
            .expect("update lumen");

        // 1. Com item_id (delegação de card) -> MCP-1: provedores com MCP nativo ou Vokia CLI aceitam delegação de card
        argo.slot.begin(None, None, None);
        let outcome_card = world.call(
            &argo,
            "delegate",
            with(work("Lumen", "Faça o card"), json!({ "item_id": card })),
        );
        let after = argo.slot.end();
        assert!(!outcome_card.is_error, "deveria aceitar delegação de card para {cli}: {}", outcome_card.text);
        assert!(outcome_card.text.starts_with(REGISTERED), "{}", outcome_card.text);
        assert_eq!(requests(&after), vec!["Faça o card"]);

        // 2. Sem item_id (conversa pura de texto) -> DEVE ACEITAR
        argo.slot.begin(None, None, None);
        let outcome_text = world.call(
            &argo,
            "delegate",
            work("Lumen", "Responda em texto"),
        );
        let after_text = argo.slot.end();
        assert!(!outcome_text.is_error, "deveria aceitar texto para {cli}: {}", outcome_text.text);
        assert!(outcome_text.text.starts_with(REGISTERED), "{}", outcome_text.text);
        assert_eq!(requests(&after_text), vec!["Responda em texto"]);
    }
}

#[test]
fn delegate_leva_ping_seconds_ao_slot_e_o_schema_publica_os_limites() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);

    argo.slot.begin(None, None, None);
    let outcome = world.call(&argo, "delegate", with(work("lumen", "Revise"), json!({ "ping_seconds": 45 })));
    let with_ping = argo.slot.end();
    argo.slot.begin(None, None, None);
    world.call(&argo, "delegate", work("lumen", "Revise"));
    let without_ping = argo.slot.end();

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
    let argo = world.leader(project);
    let card = world.create(&argo, "Login");

    argo.slot.begin(None, None, None);
    let accepted = world.call(
        &argo,
        "delegate",
        with(work("Lumen", "Ajuste o login"), json!({ "item_id": card, "kind": "implementar" })),
    );
    let missing_returns = world.call(
        &argo,
        "delegate",
        json!({ "agent": "Vigil", "what": "Revisar", "why": "Pedido", "task": "Revise", "done": "Ok" }),
    );
    let collected = argo.slot.end();

    assert!(!accepted.is_error, "{}", accepted.text);
    assert!(missing_returns.is_error);
    assert!(missing_returns.text.starts_with("Informe o campo returns "), "{}", missing_returns.text);
    assert_eq!(collected.delegations.len(), 1);
    let request = &collected.delegations[0].request;
    assert!(request.starts_with("<papel>Você é Lumen"), "{request}");
    assert!(request.contains(&format!("<tarefa tipo=\"implementar\" card=\"{card}\">")), "{request}");
    assert!(request.contains("<retorno>Devolva o resultado</retorno>"), "{request}");
}

#[test]
fn delegate_aceita_o_id_interno_do_agente_alem_do_nome() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);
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

    argo.slot.begin(None, None, None);
    let outcome = world.call(&argo, "delegate", work(lyra.id.as_str(), "Revise a API"));
    let collected = argo.slot.end();

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(collected.delegations.len(), 1);
    assert_eq!(collected.delegations[0].agent, lyra.id);
}

#[test]
fn delegate_com_request_do_schema_antigo_vira_task_e_mantem_o_brief_obrigatorio() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);

    argo.slot.begin(None, None, None);
    let legacy_only = world.call(&argo, "delegate", json!({ "agent": "Lumen", "request": "Revise o login" }));
    let mut legacy_brief = work("Lumen", "ignorado");
    legacy_brief.as_object_mut().unwrap().remove("task");
    legacy_brief["request"] = json!("Revise o login");
    let accepted = world.call(&argo, "delegate", legacy_brief);
    let collected = argo.slot.end();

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
fn post_channel_message_no_geral_grava_no_canal_geral() {
    let world = world();
    let project = world.project("a");
    let lumen = world.agent("lumen", "Lumen", project);

    let posted = world.call(&lumen, "post_channel_message", json!({ "channel": "#geral", "text": "Oi!" }));
    assert!(!posted.is_error, "{}", posted.text);

    let general = channels_of(&world, project, crate::db::HistoryScope::General);
    assert_eq!(general, vec![("Oi!".to_string(), Some(0))], "o #geral é o canal 0");
}

// Visto no #geral: o líder avisava o canal de dentro da sessão do card.
#[test]
fn post_channel_message_em_sessao_de_card_e_recusado_em_qualquer_canal() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);
    let lumen = world.agent("lumen", "Lumen", project);
    let members = ["lumen".to_string(), "argo".to_string()];
    let dev = world.db().create_channel(project, "dev", &members).expect("canal").id;
    let card = world.create(&argo, "Card em execução");
    let post = |channel: &str| world.call(&lumen, "post_channel_message", json!({ "channel": channel, "text": "Comecei" }));

    lumen.slot.begin(Some(&card), None, None);
    for channel in ["#geral", "dev"] {
        let refused = post(channel);
        assert!(refused.is_error, "{channel}: {}", refused.text);
        assert_eq!(refused.text, CARD_SESSION_POST);
    }
    let output = run(async {
        tokio::process::Command::new(vokia_cli_bin())
            .args(["post-channel-message", "--channel", "geral", "--text", "Comecei"])
            .env("VOKIA_URL", world.server.url())
            .env("VOKIA_TOKEN", lumen.token.as_str())
            .output()
            .await
    })
    .expect("vokia-cli executa");
    let shown = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    assert!(!output.status.success(), "{shown}");
    assert!(shown.contains(CARD_SESSION_POST), "{shown}");
    assert!(channels_of(&world, project, crate::db::HistoryScope::All).is_empty(), "nada foi gravado");

    lumen.slot.end();
    for channel in ["#geral", "dev"] {
        let posted = post(channel);
        assert!(!posted.is_error, "{channel}: {}", posted.text);
    }
    assert_eq!(
        channels_of(&world, project, crate::db::HistoryScope::Channel(dev)),
        vec![("Comecei".to_string(), Some(dev))]
    );
}

// Visto na jornada: o líder postava "@Flint, leia o arquivo" e dizia ao usuário que a resposta viria no canal.
#[test]
fn mencionar_agente_no_canal_avisa_que_isso_nao_o_aciona() {
    let world = world();
    let project = world.project("a");
    let lumen = world.agent("lumen", "Lumen", project);
    let post = |text: &str| world.call(&lumen, "post_channel_message", json!({ "channel": "geral", "text": text })).text;

    let calling = post("@Flint, leia o arquivo e responda aqui.");
    assert!(calling.contains("Flint") && calling.contains("delegate"), "{calling}");
    assert!(!post("Terminei a tela. @Lumen").contains("delegate"), "citar a si mesmo não é chamar ninguém");
    assert!(!post("Terminei a tela.").contains("delegate"));
}

#[test]
fn delegate_com_tipo_invalido_ou_nao_objeto_detalha_o_campo_e_o_tipo_esperado() {
    let world = world();
    let project = world.project("a");
    let argo = world.leader(project);

    argo.slot.begin(None, None, None);
    let wrong_type = world.call(
        &argo,
        "delegate",
        with(work("Lumen", "Revise o login"), json!({ "ping_seconds": "30" })),
    );
    let non_object = world.call(&argo, "delegate", json!(["invalido"]));
    assert!(argo.slot.end().delegations.is_empty());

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
    let argo = world.leader(project);

    argo.slot.begin(None, None, None);
    let without_notify = world.call(
        &argo,
        "delegate",
        json!({ "agent": "Lumen", "task": "Verifique o card" }),
    );
    let with_notify = world.call(
        &argo,
        "delegate",
        json!({ "agent": "Lumen", "task": "Verifique o card", "notify": true }),
    );
    let collected = argo.slot.end();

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
    let argo = world.leader(project);
    let _vexa = world.agent("Lumen", "Lumen", project);

    let created = world.call(
        &argo,
        "create_card",
        json!({ "title": "Ajuste ponta a ponta", "description": "Fazer tudo direto." }),
    );
    assert!(!created.is_error, "{}", created.text);
    let card_id = world.cards(project)[0].id.clone();

    let updated = world.call(
        &argo,
        "update_card",
        json!({ "id": card_id, "execution_style": "solo" }),
    );
    assert!(!updated.is_error, "{}", updated.text);

    let card_info = world.call(&argo, "read_card", json!({ "id": card_id }));
    assert!(!card_info.is_error, "{}", card_info.text);
    assert!(
        card_info.text.contains("Modo de execução: Ponta a ponta"),
        "read_card deve expor o modo solo: {}",
        card_info.text
    );

    argo.slot.begin(None, None, Some(&card_id));
    let blocked_impl = world.call(
        &argo,
        "delegate",
        with(
            work("Lumen", "Implemente a tela"),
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
        &argo,
        "delegate",
        with(
            work("Lumen", "Dê uma opinião rápida sobre a abordagem"),
            json!({ "kind": "revisar", "item_id": card_id }),
        ),
    );
    let collected = argo.slot.end();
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
    let argo = world.leader(project);
    let _vexa = world.agent("Lumen", "Lumen", project);

    let created = world.call(
        &argo,
        "create_card",
        json!({ "title": "Tarefa solo via responsavel" }),
    );
    assert!(!created.is_error, "{}", created.text);
    let card_id = world.cards(project)[0].id.clone();

    let assigned = world.call(
        &argo,
        "backlog_set_responsible",
        json!({ "item_id": card_id, "agent": "lumen", "executionStyle": "solo" }),
    );
    assert!(!assigned.is_error, "{}", assigned.text);
    let item = world.cards(project).into_iter().find(|i| i.id == card_id).unwrap();
    assert_eq!(item.who, "lumen");
    assert_eq!(item.execution_style.as_deref(), Some("solo"));
}

#[test]
fn sem_llm_escolhido_pelo_usuario_a_delegacao_de_card_pede_a_escolha_do_provedor() {
    let world = super::backlog_tests::world();
    let project = world.project("a");
    let argo = world.leader(project);
    let card = world.create(&argo, "Card sem provedor");

    argo.slot.begin(None, None, None);
    let refused = world.call(
        &argo,
        "delegate",
        with(work("Lumen", "Implemente"), json!({ "item_id": card })),
    );
    assert!(refused.is_error);
    assert!(refused.text.contains("não tem provedor configurado"), "{}", refused.text);
    assert!(argo.slot.end().delegations.is_empty());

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
    argo.slot.begin(None, None, None);
    let accepted = world.call(
        &argo,
        "delegate",
        with(work("Lumen", "Implemente"), json!({ "item_id": card })),
    );
    assert!(!accepted.is_error, "{}", accepted.text);
    assert_eq!(argo.slot.end().delegations.len(), 1);
}

