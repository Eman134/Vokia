// Falhas cobertas no turno que acaba sem resposta e na Retomada, em card, canal e #geral: trecho sumindo quando o
// turno falha; repetindo o que o "Enviar agora" já publicou; publicado na conversa de outro; e a Retomada de um pedido
// de canal respondendo no #geral, inclusive com registro sem canal ou canal excluído; e parar a tarefa do card
// descartando o que cada agente já tinha escrito ou deixando o agente ocupado na tela; e, no turno que falha, a
// mensagem já respondida voltando à fila ou a sem resposta se perdendo.
use super::*;

const RESUMING_NOTICE: &str = "Retomando o pedido interrompido de onde parou.";

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected.iter().map(|(from, text)| (from.to_string(), text.to_string())).collect()
}

// Depois do aviso ainda podem vir o líder acordado e a mensagem não confirmada, respondida de novo; o trecho não volta.
fn assert_failed_after(texts: &[(String, String)], expected: &[(&str, &str)]) {
    let notice = expected.len();
    assert!(texts.len() > notice, "{texts:?}");
    assert_eq!(texts[..notice], pairs(expected));
    assert_eq!(texts[notice].0, AGENT);
    assert!(texts[notice].1.contains("falhou"), "{texts:?}");
    assert!(texts[notice + 1..].iter().all(|(from, text)| from != AGENT || !(text == PARTIAL || text == AFTER_REPLY)), "{texts:?}");
}

impl World {
    // O que o agente respondeu depois do aviso de falha: a mensagem que voltou à fila vira um turno novo.
    fn redelivered(&self, place: &Place) -> Vec<String> {
        let texts = self.texts(place);
        let notice = texts.iter().position(|(from, text)| from == AGENT && text.contains("falhou")).expect("aviso");
        texts[notice + 1..].iter().filter(|(from, _)| from == AGENT).map(|(_, text)| text.clone()).collect()
    }

    // A tela libera o agente no `idle`: depois dele, nada do turno pode voltar ao ar.
    fn assert_freed(&self, agent: &str, place: &Place) {
        let events = self.live.lock().unwrap();
        let of_agent: Vec<&Value> = events.iter().filter(|event| event["agent"] == agent).collect();
        let freed = of_agent.iter().rposition(|event| event["type"] == "agent-state").expect("estado");
        assert_eq!(of_agent[freed]["state"], "idle", "{agent}");
        assert_eq!(of_agent[freed]["itemId"].as_str(), place.item_id.as_deref(), "{agent}");
        let ghost = of_agent[freed..].iter().find_map(|event| event["activity"]["partialText"].as_str());
        assert_eq!(ghost, None, "{agent}");
    }

    fn resume_only_run(&self) {
        let interrupted = self.command("list_interrupted_runs", json!({}));
        assert_eq!(interrupted.as_array().map(Vec::len), Some(1), "{interrupted}");
        self.command("resume_interrupted_run", json!({ "id": interrupted[0]["id"] }));
        self.wait_idle();
    }

    // Turno cortado por uma queda com o trecho já no banco, visto por quem abre o app depois.
    fn crashed_mid_turn(&self, place: &Place) -> World {
        self.start_turn(place, ENDLESS_TASK);
        wait_until("o trecho no banco", || {
            let db = self.app.state::<DbState>();
            !db.require().unwrap().live_segments().unwrap().is_empty()
        });
        self.restarted()
    }
}

#[test]
fn turno_que_falha_publica_o_trecho_na_propria_conversa() {
    let world = world("claude");
    let places = [world.card("Tela"), world.channel(), Place::default()];
    for place in &places {
        world.start_turn(place, FAILING_TASK);
        world.wait_idle();
    }
    for place in &places {
        assert_failed_after(&world.texts(place), &[("user", FAILING_TASK), (AGENT, PARTIAL)]);
    }
}

#[test]
fn turno_que_falha_depois_do_enviar_agora_publica_so_o_que_faltava() {
    let world = world("claude");
    for place in [world.card("Tela"), world.channel()] {
        world.start_turn(&place, FAILS_AFTER_STEER_TASK);
        assert_eq!(world.send(&place, STEER, true), "steered");
        world.wait_idle();

        let expected = [("user", FAILS_AFTER_STEER_TASK), (AGENT, PARTIAL), ("user", STEER), (AGENT, AFTER_REPLY)];
        assert_failed_after(&world.texts(&place), &expected);
        assert_eq!(world.messages(&place)[3]["activity"]["userReply"], REPLY);
        assert_eq!(world.redelivered(&place), Vec::<String>::new(), "mensagem respondida não volta");
    }
}

#[test]
fn turno_que_falha_devolve_a_fila_so_a_mensagem_sem_resposta() {
    let world = world("claude");
    for place in [world.card("Tela"), world.channel()] {
        world.start_turn(&place, UNANSWERED_STEER_TASK);
        assert_eq!(world.send(&place, STEER, true), "steered");
        wait_until("o texto depois da resposta", || world.live_texts().iter().any(|text| text.contains(AFTER_REPLY)));
        assert_eq!(world.send(&place, SECOND_STEER, true), "steered");
        world.wait_idle();

        assert_eq!(world.redelivered(&place), [OTHER], "{:?}", world.texts(&place));
        let received = world.received();
        // O líder acordado pela falha cita o histórico inteiro: só interessa o que voltou para o agente.
        let queued = received
            .lines()
            .rfind(|line| line.contains(SECOND_STEER) && !line.contains("mensagens_recentes"))
            .unwrap();
        assert!(!queued.contains(STEER), "{queued}");
    }
}

#[test]
fn retomar_pedido_de_canal_responde_no_canal_de_origem() {
    let world = world("claude");
    let place = world.channel();
    let reopened = world.crashed_mid_turn(&place);
    reopened.resume_only_run();

    let expected = pairs(&[("user", ENDLESS_TASK), (AGENT, PARTIAL), (AGENT, RESUMING_NOTICE), (AGENT, OTHER)]);
    assert_eq!(reopened.texts(&place), expected);
    assert!(reopened.texts(&Place::default()).is_empty(), "nada vaza para o #geral");
    world.stop(&place);
}

#[test]
fn retomar_registro_sem_canal_ou_de_canal_excluido_responde_no_geral() {
    for delete_channel in [false, true] {
        let world = world("claude");
        let place = world.channel();
        let reopened = world.crashed_mid_turn(&place);
        {
            let db = reopened.app.state::<DbState>();
            let db = db.require().unwrap();
            if delete_channel {
                db.delete_channel(reopened.project, place.channel_id.unwrap()).unwrap();
            } else {
                db.conn().unwrap().execute("UPDATE orch_runs SET channel_id = NULL", []).unwrap();
            }
        }
        reopened.resume_only_run();

        let general = reopened.texts(&Place::default());
        assert_eq!(general, pairs(&[(AGENT, RESUMING_NOTICE), (AGENT, OTHER)]), "excluído: {delete_channel}");
        world.stop(&place);
    }
}

#[test]
fn parar_a_tarefa_publica_o_trecho_de_cada_agente_sem_repetir_o_do_enviar_agora() {
    let world = world("claude");
    let place = world.card("Tela");
    world.start_turn(&place, ENDLESS_TASK);
    assert_eq!(world.send(&place, STEER, true), "steered");
    wait_until("o texto depois da resposta", || world.live_texts().iter().any(|text| text.contains(AFTER_REPLY)));
    world.start_turn_for("lumen", &place, ENDLESS_TASK);

    world.command("stop_task_run", json!({ "projectId": world.project, "itemId": place.item_id }));
    world.wait_idle();

    for agent in [AGENT, "lumen"] {
        world.assert_freed(agent, &place);
    }
    let mut expected = pairs(&[("user", ENDLESS_TASK), (AGENT, PARTIAL), ("user", STEER), ("user", ENDLESS_TASK)]);
    let texts = world.texts(&place);
    assert_eq!(texts[..4], expected, "{texts:?}");
    let mut published = texts[4..].to_vec();
    published.sort();
    expected = pairs(&[(AGENT, AFTER_REPLY), ("lumen", PARTIAL)]);
    assert_eq!(published, expected, "{texts:?}");
}
