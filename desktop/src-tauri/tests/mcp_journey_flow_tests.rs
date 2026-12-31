// Falhas cobertas, todas vistas na jornada com o Claude real: a tool de exclusão apagava o card sem cartão; qualquer
// mensagem fechava a decisão aberta; a resposta chegava a outra instância sem o pedido; ajustar o plano iniciava o card;
// id de card apagado voltava com o histórico alheio; responder a confirmação recriava o card apagado e a prendia ao card alvo; a tela regravava a coluna antiga e tirava o card da revisão; prioridade pedida só virava texto; id público recusado pelas tools.
use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use super::command_confirmation_tests::{setup, Sandbox};
use crate::agents::Agent;
use crate::db::{LayerDraft, OrchestrationSeed, OrchestrationSettings, PlacementDraft, TeamDraft};
use crate::events::{DecisionKind, Speaker};
use crate::orchestrator::command_consent::{COMMAND_CONFIRM_ALLOW, COMMAND_CONFIRM_DENY};
use crate::state::{AppState, PendingDecision, RequestContext};

const ORIGINAL_REQUEST: &str = "Pinte a fachada da loja com a cor que eu escolher";

fn card_exists(world: &World, project: i64, id: &str) -> bool {
    world.db().list_backlog(project).unwrap().items.iter().any(|item| item.id == id)
}

fn answer(world: &World, id: u64, text: &str) {
    let app = world.app.handle().clone();
    tauri::async_runtime::block_on(async {
        let state = app.state::<AppState>();
        crate::orchestrator::answer_decision(&app, &state, id, text).await
    })
    .expect("responder a decisão");
}

fn say(world: &World, project: i64, item_id: Option<&str>, text: &str) {
    let app = world.app.handle().clone();
    let context = RequestContext::new(None, item_id.map(str::to_string), None);
    tauri::async_runtime::block_on(async {
        let state = app.state::<AppState>();
        crate::orchestrator::handle_request(&app, &state, text, Agent::ember(), project, context).await
    })
    .expect("enviar a mensagem");
}

fn ask_color(world: &World, project: i64) -> u64 {
    let options = vec!["Azul".to_string(), "Verde".to_string()];
    let id = world
        .db()
        .insert_decision(&crate::db::NewDecision {
            project_id: project,
            item_id: None,
            agent: Agent::ember().as_str(),
            kind: "escolha",
            title: "Qual cor?",
            detail: "",
            options: &options,
            questions: &[],
            request: ORIGINAL_REQUEST,
            channel_id: None,
            created_at: 1,
        })
        .expect("decisão gravada") as u64;
    let pending = PendingDecision {
        agent: Agent::ember(),
        project_id: project,
        kind: DecisionKind::Escolha,
        title: "Qual cor?".to_string(),
        detail: String::new(),
        request: ORIGINAL_REQUEST.to_string(),
        item_id: None,
        options,
        questions: Vec::new(),
        channel_id: None,
        room_id: None,
    };
    world.app.state::<AppState>().decisions.lock().unwrap().insert(id, pending);
    id
}

fn is_open(world: &World, id: u64) -> bool {
    world.app.state::<AppState>().decisions.lock().unwrap().contains_key(&id)
}

fn request_deletion(world: &World, who: &Caller, cited: &str) -> u64 {
    let outcome = world.call(who, "backlog_delete_item", json!({ "item_id": cited }));
    assert!(!outcome.is_error, "{}", outcome.text);
    let reply: Value = serde_json::from_str(&outcome.text).expect("JSON de confirmação pendente");
    assert_eq!(reply["status"], "awaiting_user_confirmation", "{reply}");
    reply["decisionId"].as_u64().expect("decisionId")
}

#[test]
fn excluir_card_pela_tool_espera_o_usuario_e_so_apaga_depois_de_confirmado() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    let card = world.create(&ember, "Card a excluir");

    let denied = request_deletion(&world, &ember, &card);
    assert!(card_exists(&world, project, &card), "nada é apagado antes da resposta");
    answer(&world, denied, COMMAND_CONFIRM_DENY);
    assert!(card_exists(&world, project, &card), "recusar mantém o card");

    let allowed = request_deletion(&world, &ember, &card);
    answer(&world, allowed, COMMAND_CONFIRM_ALLOW);
    assert!(!card_exists(&world, project, &card), "confirmar apaga");

    let missing = world.call(&ember, "backlog_delete_item", json!({ "item_id": card }));
    assert!(missing.is_error, "card inexistente não abre cartão: {}", missing.text);
}

#[test]
fn a_confirmacao_pertence_a_conversa_em_que_foi_pedida_e_diz_qual_card() {
    const CHANNEL: i64 = 7;
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    let target = world.create(&ember, "Guia de contribuição");
    let home = world.create(&ember, "Card da conversa");
    let origin_of = |id: u64| {
        let state = world.app.state::<AppState>();
        let decisions = state.decisions.lock().unwrap();
        let pending = &decisions[&id];
        (pending.item_id.clone(), pending.channel_id, pending.detail.clone())
    };

    let channel_key = (project, Agent::ember(), None);
    world.app.state::<AppState>().flow.lock().unwrap().agent_channels.insert(channel_key, CHANNEL);
    let (item, channel, detail) = origin_of(request_deletion(&world, &ember, &target));
    assert_eq!((item, channel), (None, Some(CHANNEL)), "pedido no canal fica no canal, não no card alvo");
    assert!(detail.contains("Guia de contribuição"), "{detail}");

    ember.slot.begin(Some(&home), None, None);
    let from_card = world.command(&ember, "delete_backlog_item", json!({ "projectId": project, "itemId": home }));
    let reply: Value = serde_json::from_str(&from_card.text).expect("JSON");
    assert_eq!(origin_of(reply["decisionId"].as_u64().unwrap()).0, Some(home), "pedido na thread do card fica nela");
}

#[test]
fn edicao_atrasada_da_tela_nao_recria_card_apagado() {
    let world = world();
    let project = world.project("apagado");
    let ember = world.agent("ember", "Ember", project);
    let id = world.create(&ember, "Card a excluir");
    let stale = world.db().read_card(project, &id).unwrap();
    world.db().delete_backlog_item_with_cascade(project, &id, false).unwrap();

    let saved = world.command(
        &ember,
        "save_backlog_item",
        json!({ "projectId": project, "item": stale, "base": stale }),
    );

    assert!(saved.is_error, "{}", saved.text);
    assert!(!card_exists(&world, project, &id));
}

// Falha coberta: a tela editava uma cópia velha do card e, ao gravar, apagava o histórico, a pergunta e a etiqueta que o
// agente tinha acabado de acrescentar.
#[test]
fn edicao_da_tela_sobre_copia_velha_mantem_o_que_o_agente_gravou() {
    let world = world();
    let project = world.project("mescla");
    let ember = world.agent("ember", "Ember", project);
    let id = world.create(&ember, "Card compartilhado");
    let edit = |base: &Value, item: &Value| {
        let saved = world.command(&ember, "save_backlog_item", json!({ "projectId": project, "base": base, "item": item }));
        assert!(!saved.is_error, "{}", saved.text);
        serde_json::to_value(world.db().read_card(project, &id).unwrap()).unwrap()
    };
    let start = serde_json::to_value(world.db().read_card(project, &id).unwrap()).unwrap();
    let mut seeded = start.clone();
    seeded["tags"] = json!(["loja", "velha"]);
    seeded["criteria"] = json!([{ "id": "c1", "text": "Um", "done": false }, { "id": "c2", "text": "Dois", "done": false }]);
    let screen = edit(&start, &seeded);

    let mut by_agent = screen.clone();
    by_agent["tags"] = json!(["loja", "velha", "do-agente"]);
    by_agent["criteria"][0]["done"] = json!(true);
    by_agent["title"] = json!("Título do agente");
    let mut history = by_agent["activity"].as_array().cloned().unwrap_or_default();
    history.push(json!({ "id": "a-agente", "text": "Agente trabalhou", "at": "agora" }));
    by_agent["activity"] = json!(history);
    edit(&screen, &by_agent);

    let mut by_user = screen.clone();
    by_user["tags"] = json!(["loja", "do-usuario"]);
    by_user["criteria"][1]["done"] = json!(true);
    let merged = edit(&screen, &by_user);

    assert_eq!(merged["tags"], json!(["loja", "do-agente", "do-usuario"]));
    assert_eq!((&merged["criteria"][0]["done"], &merged["criteria"][1]["done"]), (&json!(true), &json!(true)));
    assert_eq!(merged["title"], "Título do agente");
    assert!(merged["activity"].to_string().contains("Agente trabalhou"), "{merged}");
}

// Falha coberta: o agente recebia "Aprovado" só com o título do cartão, sem saber o que foi aprovado, e repetia o pedido.
#[test]
fn aprovar_leva_ao_agente_o_que_foi_aprovado() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, _) = setup(&world, &sandbox);
    let id = ask_color(&world, project);
    if let Some(pending) = world.app.state::<AppState>().decisions.lock().unwrap().get_mut(&id) {
        pending.kind = DecisionKind::Aprovacao;
        pending.title = "Os arquivos estão prontos".to_string();
        pending.detail = "Aguardo sua confirmação para criar o commit.".to_string();
        pending.options = Vec::new();
    }

    answer(&world, id, "Aprovado");

    let received = sandbox.received();
    assert!(received.contains("Aguardo sua confirmação para criar o commit."), "{received}");
    assert!(received.contains("Faça o que foi aprovado"), "{received}");
}

#[test]
fn mensagem_sobre_outro_assunto_nao_responde_a_decisao_aberta() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, _) = setup(&world, &sandbox);
    let id = ask_color(&world, project);

    say(&world, project, None, "Anota uma tarefa para pintar a parede dos fundos de azul no mês que vem");
    assert!(is_open(&world, id), "outro assunto mantém a decisão aberta");

    say(&world, project, None, "pode ser azul");
    assert!(!is_open(&world, id), "citar uma das opções responde");
}

#[test]
fn resposta_da_decisao_leva_o_pedido_original_ao_agente() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, _) = setup(&world, &sandbox);
    let id = ask_color(&world, project);

    answer(&world, id, "Verde");

    let received = sandbox.received();
    assert!(received.contains("Verde"), "{received}");
    assert!(received.contains(ORIGINAL_REQUEST), "quem retoma precisa do pedido: {received}");
}

// Falha coberta: o "?" dos campos opcionais entre crases virava uma rodada de perguntas com a assinatura como texto.
#[test]
fn entrega_que_descreve_tipos_em_codigo_nao_abre_pergunta() {
    let world = world();
    let sandbox = Sandbox::replying(
        "Lote 2/5 concluído.\n\n### API do resolvedor\n\
         - Entrada: `{ paused?, hasError?, state: AgentState, justFinished? }`\n\
         - Saída: `{ kind, glyph: StateGlyphId, toolCategory?, waitTotal? }`",
    );
    let (project, _) = setup(&world, &sandbox);

    say(&world, project, None, "Implemente o resolvedor de estados");

    let decisions = world.app.state::<AppState>().decisions.lock().unwrap().clone();
    assert!(decisions.is_empty(), "{:?}", decisions.values().map(|pending| &pending.questions).collect::<Vec<_>>());
}

#[test]
fn pergunta_que_cita_codigo_continua_virando_decisao() {
    let world = world();
    let sandbox = Sandbox::replying("Ajuste do resolvedor\n\nPosso remover o campo `paused?` do resolvedor?");
    let (project, _) = setup(&world, &sandbox);

    say(&world, project, None, "Revise o resolvedor de estados");

    let decisions = world.app.state::<AppState>().decisions.lock().unwrap().clone();
    let details: Vec<&str> = decisions.values().map(|pending| pending.detail.as_str()).collect();
    assert_eq!(details, ["Posso remover o campo paused? do resolvedor?"]);
}

#[test]
fn request_decision_com_tipo_em_codigo_no_detalhe_e_aceita() {
    let world = world();
    let sandbox = Sandbox::new();
    let (_, ember) = setup(&world, &sandbox);
    ember.slot.begin(None, None, None);

    let outcome = world.call(
        &ember,
        "request_decision",
        json!({ "kind": "pergunta", "title": "Qual formato manter?", "detail": "Hoje a entrada é `{ paused? , since? }`." }),
    );

    assert!(!outcome.is_error, "{}", outcome.text);
}

#[test]
fn ajustar_plano_proposto_nao_inicia_o_card_e_proibe_implementar() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    let card = world.create(&ember, "Card planejado");
    let saved = world.call(
        &ember,
        "save_item_plan",
        json!({ "item_id": card, "state": "proposto", "proposal": "#plano-pronto\n#lote 1|Base|Meta|Tarefa" }),
    );
    assert!(!saved.is_error, "{}", saved.text);

    say(&world, project, Some(&card), "Ajuste o plano do item \"Card planejado\": quero duas etapas");

    let column = world.db().read_card(project, &card).unwrap().column;
    assert_ne!(column.as_deref(), Some("In progress"), "ajustar o plano não é executar");
    let received = sandbox.received();
    assert!(
        received.contains("Plano ainda não aprovado") || received.contains("Plan not approved yet"),
        "o agente precisa saber que não pode implementar: {received}"
    );
}

#[test]
fn id_de_card_apagado_com_historico_nao_volta() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, ember) = setup(&world, &sandbox);
    let first = world.create(&ember, "Primeiro card");
    say(&world, project, Some(&first), "Alguma novidade neste card?");
    let confirmation = request_deletion(&world, &ember, &first);
    answer(&world, confirmation, COMMAND_CONFIRM_ALLOW);

    let second = world.create(&ember, "Segundo card");
    assert_ne!(first, second, "o id apagado carrega a conversa do card antigo");
}

#[test]
fn prioridade_e_id_publico_valem_nas_tools_de_card() {
    let world = world();
    let project = world.project("prioridade");
    let ember = world.agent("ember", "Ember", project);
    let created = world.call(&ember, "create_card", json!({ "title": "Card urgente", "priority": "Alta" }));
    assert!(!created.is_error, "{}", created.text);
    let card = world.cards(project).into_iter().find(|card| card.title == "Card urgente").expect("card");
    assert_eq!(card.priority.as_deref(), Some("Alta"));

    let coded = world.call(
        &ember,
        "backlog_set_responsible",
        json!({ "item_id": card.id, "agent": "flint", "public_id": "MSG01" }),
    );
    assert!(!coded.is_error, "{}", coded.text);
    let updated = world.call(&ember, "update_card", json!({ "id": "msg01", "effort": 2 }));
    assert!(!updated.is_error, "{}", updated.text);
    let stored = world.db().read_card(project, &card.id).unwrap();
    assert_eq!(stored.effort, Some(2));
}

#[test]
fn gravar_o_card_desatualizado_nao_desfaz_o_envio_para_revisao() {
    let world = world();
    let project = world.project("revisao");
    let flint = world.agent("flint", "Flint", project);
    let id = world.create(&flint, "Mensagens da loja");
    let db = world.db();
    db.advance_card(project, &id, "In progress").unwrap();
    let mut stale = db.read_card(project, &id).unwrap();
    stale.description = Some("Editado na tela".to_string());

    let sent = world.call(&flint, "submit_for_review", json!({ "item_id": id }));
    assert!(!sent.is_error, "{}", sent.text);
    let saved = world.call(
        &flint,
        "app_command_call",
        json!({ "name": "save_backlog_item", "arguments": { "projectId": project, "item": stale } }),
    );
    assert!(!saved.is_error, "{}", saved.text);

    let stored = db.read_card(project, &id).unwrap();
    assert_eq!(stored.column.as_deref(), Some("In review"));
    assert_eq!(stored.description.as_deref(), Some("Editado na tela"));
}

const TWO_LOTS: &str = "#plano-pronto\n#lote 1|Criar|Arquivos criados|Criar os arquivos\n#lote 2|Verificar|Conteúdo confere|Conferir";

fn user_card(world: &World, project: i64, title: &str) -> String {
    let card: crate::db::NewCard = serde_json::from_value(json!({ "title": title, "origin": "usuario" })).expect("card do usuário");
    world.db().create_card(project, &card).expect("criar o card").id
}

fn plan_state(world: &World, project: i64, id: &str) -> String {
    let plans = world.db().list_backlog(project).unwrap().plans;
    plans.into_iter().find(|plan| plan.item_id == id).expect("plano gravado").state
}

fn stage_titles(world: &World, project: i64, id: &str) -> Vec<String> {
    world.db().plan_stages(project, id).unwrap().into_iter().map(|stage| stage.title).collect()
}

#[test]
fn agente_nao_aprova_o_plano_do_card_do_usuario() {
    let world = world();
    let project = world.project("aprovacao");
    let argo = world.agent("argo", "Argo", project);
    let direct = user_card(&world, project, "Mensagens da loja");
    let by_command = user_card(&world, project, "Outra entrega");
    let linked = json!({ "id": "documento-1", "name": "Pedido completo", "meta": "triagem" });

    let saved = world.call(
        &argo,
        "save_item_plan",
        json!({ "item_id": direct, "state": "vinculado", "proposal": TWO_LOTS, "plan": linked, "agent": "argo", "public_id": "MSG01" }),
    );
    assert!(!saved.is_error, "{}", saved.text);
    assert!(saved.text.contains("só o usuário aprova"), "{}", saved.text);
    let called = world.call(
        &argo,
        "app_command_call",
        json!({ "name": "save_item_plan", "arguments": { "projectId": project, "itemId": by_command,
            "plan": { "state": "vinculado", "proposal": TWO_LOTS, "plan": linked, "agent": "argo" } } }),
    );
    assert!(!called.is_error, "{}", called.text);

    for card in [&direct, &by_command] {
        assert_eq!(plan_state(&world, project, card), "proposto");
        assert!(stage_titles(&world, project, card).is_empty());
    }

    world.db().start_card(project, &direct).unwrap();
    assert_eq!(plan_state(&world, project, &direct), "vinculado");
    assert_eq!(stage_titles(&world, project, &direct), ["Criar", "Verificar"], "o id público do card não pode esconder as etapas");
}

// Falha coberta: o usuário aprovou um plano e, antes de o trabalho começar, o agente o trocava por outro sem nova aprovação.
#[test]
fn plano_aprovado_e_reescrito_antes_de_comecar_volta_a_esperar_o_usuario() {
    let world = world();
    let project = world.project("reescrita");
    let argo = world.agent("argo", "Argo", project);
    let card = user_card(&world, project, "Mensagens da loja");
    let linked = json!({ "id": card, "name": "Mensagens da loja", "meta": "~5min" });
    let approved = serde_json::from_value(json!({ "state": "vinculado", "proposal": TWO_LOTS, "plan": linked })).unwrap();
    assert!(world.db().save_item_plan(project, &card, &approved).unwrap());
    let save = |proposal: &str| {
        let saved = world.call(&argo, "save_item_plan", json!({ "item_id": card, "state": "vinculado", "proposal": proposal, "plan": linked }));
        assert!(!saved.is_error, "{}", saved.text);
        plan_state(&world, project, &card)
    };

    assert_eq!(save(TWO_LOTS), "vinculado", "regravar o mesmo plano não pede outra aprovação");
    assert_eq!(save("#plano-pronto\n#lote 1|Outra coisa|Apagar tudo|Apagar"), "proposto");
}

// A ordem do usuário só fecha depois do turno do lembrete.
fn wait_for_reminder(world: &World, project: i64, card: &str) -> i64 {
    let deadline = std::time::Instant::now() + super::support::IO_TIMEOUT * 12;
    let key = (project, card.to_string());
    while world.app.state::<AppState>().flow.lock().unwrap().ordered.contains(&key) {
        assert!(std::time::Instant::now() < deadline, "a ordem do usuário nunca fechou");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let db = world.db();
    let conn = db.conn().unwrap();
    conn.query_row(
        "SELECT COUNT(*) FROM orch_runs WHERE item_id = ?1 AND request LIKE '%c3: Segunda linha no arquivo%'",
        [card],
        |row| row.get(0),
    )
    .unwrap()
}

// Falhas cobertas: nova etapa que devolve o plano aprovado para "proposto", desmarca o que já foi entregue e deixa o
// card preso em andamento; agente que encerra com critério aberto e ninguém retoma.
#[test]
fn nova_etapa_no_card_em_execucao_mantem_o_plano_aprovado_e_cobra_o_que_falta() {
    let world = world();
    let cli = super::support::FakeCli::new("Etapa feita.");
    super::support::use_fake_claude(&world.app, &cli.program);
    let sandbox = Sandbox::new();
    let (project, _) = setup(&world, &sandbox);
    let argo = world.agent("argo", "Argo", project);
    let card = user_card(&world, project, "Mensagens da loja");
    let plan = json!({ "item_id": card, "state": "proposto", "proposal": TWO_LOTS, "agent": "argo" });
    assert!(!world.call(&argo, "save_item_plan", plan).is_error);
    let db = world.db();
    db.start_card(project, &card).unwrap();
    let plan_id = format!("plano-{card}");
    for criterion in db.plan_criteria(project, &card).unwrap() {
        db.set_artifact_criterion(project, &plan_id, &criterion.id, true).unwrap();
    }

    let extended = format!("{TWO_LOTS}\n#lote 3|Acrescentar|Segunda linha no arquivo|Escrever a linha");
    let saved = world.call(&argo, "save_item_plan", json!({ "item_id": card, "state": "proposto", "proposal": extended, "agent": "argo" }));
    assert!(!saved.is_error, "{}", saved.text);
    assert!(!saved.text.contains("só o usuário aprova"), "o plano já está aprovado: {}", saved.text);
    assert_eq!(plan_state(&world, project, &card), "vinculado");
    assert_eq!(stage_titles(&world, project, &card), ["Criar", "Verificar", "Acrescentar"]);
    let done: Vec<bool> = db.plan_criteria(project, &card).unwrap().iter().map(|criterion| criterion.done).collect();
    assert_eq!(done, [true, true, false], "o que já foi entregue continua marcado");

    return_with_change(&world, project, &card);
    let reminded = wait_for_reminder(&world, project, &card);
    assert_eq!(reminded, 1, "o lembrete sai uma vez, com o que falta");
    assert_eq!(db.read_card(project, &card).unwrap().column.as_deref(), Some("In progress"), "com etapa aberta não vai para revisão");
}

fn seed_flow_led_by_argo(world: &World, project: i64) {
    let placement = |agent: &str| PlacementDraft {
        agent_id: agent.to_string(), team_id: "time".to_string(), layer_id: "base".to_string(), instructions: String::new(),
        max_instances: 1, pos_x: None, pos_y: None, criteria: String::new(), max_worktrees: None,
    };
    let seed = OrchestrationSeed {
        settings: OrchestrationSettings::default(),
        layers: vec![LayerDraft { id: None, name: "Base".to_string(), description: String::new(), kind: "planejar".to_string(), instructions: String::new() }],
        team: TeamDraft { id: None, name: "Time".to_string(), instructions: None },
        leader_agent: Some("argo".to_string()),
        start: None,
        end: None,
        placements: vec![placement("argo"), placement("vigil")],
        gateways: Vec::new(),
        edges: Vec::new(),
    };
    assert!(world.db().seed_orchestration_for_project(project, &seed).unwrap());
}

// Falha coberta: com o processo do agente vivo no canal, a primeira pergunta no card abria a sessão nova sem a conversa
// que o card já tinha.
#[test]
fn pergunta_no_card_leva_a_conversa_dele_mesmo_com_o_agente_ativo_no_canal() {
    let world = world();
    let sandbox = Sandbox::new();
    let (project, _) = setup(&world, &sandbox);
    let card = user_card(&world, project, "Moeda da loja");
    world
        .db()
        .insert_message(project, Speaker::User, Speaker::User, "A moeda da loja é o Real.", 1, None, Some(&card), None, None, None)
        .unwrap();
    say(&world, project, None, "Bom dia");
    assert!(!sandbox.received().contains("moeda da loja é o Real"), "no canal a conversa do card não entra");

    say(&world, project, Some(&card), "Qual moeda eu escolhi?");

    assert!(sandbox.received().contains("moeda da loja é o Real"), "{}", sandbox.received());
}

// Falha coberta: "quem:Argo" comparado com o id "argo" recusava o roteiro e aprovava o plano sem nenhuma etapa.
#[test]
fn roteiro_com_o_nome_do_agente_cria_as_etapas_do_lider_que_executa_o_card() {
    let world = world();
    let project = world.project("roteiro");
    let argo = world.agent("argo", "Argo", project);
    seed_flow_led_by_argo(&world, project);
    let card = user_card(&world, project, "Mensagens da loja");
    let owned = world.call(&argo, "backlog_set_responsible", json!({ "item_id": card, "agent": "Argo" }));
    assert!(!owned.is_error, "{}", owned.text);
    let db = world.db();
    assert_eq!(db.read_card(project, &card).unwrap().who, "argo", "o cenário só vale com o líder do flow como dono do card");
    let proposal = format!("{TWO_LOTS}\n#roteiro 1|quem:Argo~apos:0~passo:criar\n#roteiro 2|quem:Vigil~apos:1~passo:conferir");
    let saved = world.call(&argo, "save_item_plan", json!({ "item_id": card, "state": "proposto", "proposal": proposal, "agent": "argo" }));
    assert!(!saved.is_error, "{}", saved.text);

    db.start_card(project, &card).unwrap();

    let owners: Vec<String> = db.plan_stages(project, &card).unwrap().into_iter().map(|stage| stage.who).collect();
    assert_eq!(owners, ["argo", "vigil"]);
}

// Falha coberta: agente criado pelo usuário tem id próprio, diferente do nome; o roteiro com o nome dele dava a etapa a
// ninguém.
#[test]
fn roteiro_reconhece_pelo_nome_o_agente_criado_pelo_usuario() {
    let world = world();
    let project = world.project("roteiro-proprio");
    let argo = world.agent("argo", "Argo", project);
    let registry = world.app.state::<crate::agents::AgentRegistry>();
    let team = registry.team().unwrap();
    let mut created = team.profiles().last().unwrap().clone();
    created.id = crate::events::Agent::from_stored("agente7").unwrap();
    created.name = "Bia Souza".to_string();
    registry.adopt(vec![created]).unwrap();
    for by_command in [false, true] {
        let card = user_card(&world, project, if by_command { "Pelo comando" } else { "Pela tool" });
        let proposal = format!("{TWO_LOTS}\n#roteiro 1|quem:Argo~apos:0~passo:criar\n#roteiro 2|apos:1~quem: Bia Souza~passo:conferir");
        let saved = if by_command {
            let plan = json!({ "state": "proposto", "proposal": proposal, "agent": "argo" });
            world.call(&argo, "app_command_call", json!({ "name": "save_item_plan", "arguments": { "projectId": project, "itemId": card, "plan": plan } }))
        } else {
            world.call(&argo, "save_item_plan", json!({ "item_id": card, "state": "proposto", "proposal": proposal, "agent": "argo" }))
        };
        assert!(!saved.is_error, "{}", saved.text);
        world.db().start_card(project, &card).unwrap();
        let owners: Vec<String> = world.db().plan_stages(project, &card).unwrap().into_iter().map(|stage| stage.who).collect();
        assert_eq!(owners, ["argo", "agente7"]);
    }
}

// Falha coberta: um segundo cartão "Aprovar" além do plano; o usuário clicava nele, o trabalho começava e o plano seguia
// como proposta.
#[test]
fn plano_que_espera_o_usuario_nao_ganha_outro_cartao_de_aprovacao() {
    let world = world();
    let project = world.project("aprovacao-unica");
    let argo = world.agent("argo", "Argo", project);
    let card = user_card(&world, project, "Mensagens da loja");
    argo.slot.begin(Some(&card), None, None);
    let saved = world.call(&argo, "save_item_plan", json!({ "item_id": card, "state": "proposto", "proposal": TWO_LOTS, "agent": "argo" }));
    assert!(!saved.is_error, "{}", saved.text);

    let approval = world.call(&argo, "request_decision", json!({ "kind": "aprovacao", "title": "Aprovar o plano?" }));
    assert!(approval.is_error && approval.text.contains("no próprio card"), "{}", approval.text);
    let move_by_command = json!({ "name": "move_backlog_item", "arguments": { "projectId": project, "id": card, "column": "In progress" } });
    for (tool, arguments) in [("move_card", json!({ "id": card, "column": "In progress" })), ("app_command_call", move_by_command)] {
        let started = world.call(&argo, tool, arguments);
        assert!(started.is_error && started.text.contains("aprovação do usuário"), "{tool}: {}", started.text);
    }
    let question = world.call(&argo, "request_decision", json!({ "kind": "escolha", "title": "Qual cor?", "options": ["Azul", "Verde"] }));
    assert!(!question.is_error, "dúvida sobre o plano continua possível: {}", question.text);
}

#[test]
fn plano_com_texto_proprio_cria_etapas_mesmo_citando_o_id_de_um_documento() {
    let world = world();
    let project = world.project("documento");
    let argo = world.agent("argo", "Argo", project);
    let card = world.create(&argo, "Card do agente");

    let saved = world.call(
        &argo,
        "save_item_plan",
        json!({ "item_id": card, "state": "vinculado", "proposal": TWO_LOTS,
            "plan": { "id": "documento-1", "name": "Pedido", "meta": "" }, "agent": "argo" }),
    );

    assert!(!saved.is_error, "{}", saved.text);
    assert_eq!(plan_state(&world, project, &card), "vinculado");
    assert_eq!(stage_titles(&world, project, &card), ["Criar", "Verificar"]);
}

fn return_with_change(world: &World, project: i64, id: &str) {
    let app = world.app.handle().clone();
    tauri::async_runtime::block_on(async {
        let state = app.state::<AppState>();
        crate::orchestrator::return_task(&app, &state, project, id, "acrescente uma linha").await
    })
    .expect("devolver o card");
}

#[test]
fn card_devolvido_volta_para_revisao_mesmo_que_o_agente_nao_o_envie() {
    let world = world();
    let cli = super::support::FakeCli::new("Linha acrescentada.");
    super::support::use_fake_claude(&world.app, &cli.program);
    let sandbox = Sandbox::new();
    let (project, _) = setup(&world, &sandbox);
    let card = user_card(&world, project, "Mensagens da loja");
    let waiting = user_card(&world, project, "Com dúvida aberta");
    let db = world.db();
    for id in [&card, &waiting] {
        db.advance_card(project, id, "In review").unwrap();
    }

    return_with_change(&world, project, &card);
    assert_eq!(db.read_card(project, &card).unwrap().column.as_deref(), Some("In review"));

    let question = ask_color(&world, project);
    world.app.state::<AppState>().decisions.lock().unwrap().get_mut(&question).expect("decisão").item_id = Some(waiting.clone());
    return_with_change(&world, project, &waiting);
    assert_eq!(db.read_card(project, &waiting).unwrap().column.as_deref(), Some("In progress"));
}
