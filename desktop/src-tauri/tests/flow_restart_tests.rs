// Falhas cobertas no reinício com o turno no meio, em card, canal e #geral: trecho perdido; publicado na conversa de
// outro; repetindo o que já tinha virado mensagem; repetido a cada abertura ou pela Retomada; apagado pelo próprio
// encerramento do app; e trecho sobrando no banco depois de um turno que terminou, falhou ou foi parado.
use rusqlite::Connection;
use tauri::Manager;

use super::*;

const DB_FILE: &str = "vokia.db";
const RESUMING_NOTICE: &str = "Retomando o pedido interrompido de onde parou.";

impl World {
    // O que uma queda deixa no disco: uma cópia consistente do banco, aberta por outro app.
    pub(super) fn restarted(&self) -> World {
        let dir = self.dir.with_extension("reaberto");
        std::fs::create_dir_all(&dir).unwrap();
        let source = Connection::open(self.dir.join(DB_FILE)).unwrap();
        source.execute("VACUUM INTO ?1", [dir.join(DB_FILE).to_string_lossy()]).unwrap();
        let app = build_app(&dir);
        use_fake_provider(&app, "claude", &self.cli.program);
        app.manage(crate::mcp::McpState::start(app.handle().clone()));
        let world = World {
            app,
            dir,
            project: self.project,
            cli: self.cli.clone(),
            live: Arc::default(),
            runs: AtomicU64::new(100),
        };
        world.publish_interrupted();
        world
    }

    // O mesmo passo que a abertura do app executa.
    fn publish_interrupted(&self) {
        let db = self.app.state::<DbState>();
        crate::orchestrator::ephemeral_progress::publish_interrupted_segments(db.require().unwrap()).unwrap();
    }

    fn saved_texts(&self) -> Vec<String> {
        let db = self.app.state::<DbState>();
        let segments = db.require().unwrap().live_segments().unwrap();
        segments.into_iter().map(|segment| segment.progress.text).collect()
    }

    fn wait_saved(&self, text: &str) {
        wait_until("o trecho no banco", || self.saved_texts().iter().any(|saved| saved.contains(text)));
    }

    // Turno parado no meio, com um trecho já publicado por uma mensagem e outro ainda só no ar.
    fn interrupted_after_steer(&self, to: &str, place: &Place) {
        self.live.lock().unwrap().clear();
        assert_eq!(self.send_to(to, place, ENDLESS_TASK, false), "started");
        wait_until("o trecho parcial na tela", || self.live_texts().iter().any(|text| text.contains(PARTIAL)));
        assert_eq!(self.send_to(to, place, STEER, true), "steered");
        wait_until("o texto depois da resposta", || self.live_texts().iter().any(|text| text.contains(AFTER_REPLY)));
    }
}

fn pairs(expected: &[(&str, &str)]) -> Vec<(String, String)> {
    expected.iter().map(|(from, text)| (from.to_string(), text.to_string())).collect()
}

#[test]
fn reiniciar_no_meio_do_turno_mantem_o_trecho_de_cada_replica_na_propria_conversa() {
    let world = world("claude");
    let (card, channel, general) = (world.card("Tela"), world.channel(), Place::default());
    let (second, third) = (format!("{EMBER}-2"), format!("{EMBER}-3"));
    world.interrupted_after_steer(EMBER, &card);
    world.interrupted_after_steer(&second, &channel);
    world.start_turn_for(&third, &general, ENDLESS_TASK);
    wait_until("os três trechos no banco", || {
        let saved = world.saved_texts();
        saved.len() == 3 && saved.iter().filter(|text| text.contains(AFTER_REPLY)).count() == 2
    });

    let reopened = world.restarted();
    reopened.publish_interrupted();
    for (place, agent) in [(&card, EMBER), (&channel, second.as_str())] {
        let expected = pairs(&[("user", ENDLESS_TASK), (agent, PARTIAL), ("user", STEER), (agent, AFTER_REPLY)]);
        assert_eq!(reopened.texts(place), expected);
        let recovered = &reopened.messages(place)[3];
        assert_eq!(recovered["activity"]["userReply"], REPLY);
        assert!(files_of(recovered)[0].ends_with("parado.txt"), "{recovered}");
        assert_eq!(recovered["activity"]["tools"][0]["status"], "failed", "{recovered}");
    }
    assert_eq!(reopened.texts(&general), pairs(&[("user", ENDLESS_TASK), (third.as_str(), PARTIAL)]));
    assert!(reopened.saved_texts().is_empty());

    for (agent, place) in [(EMBER, &card), (second.as_str(), &channel), (third.as_str(), &general)] {
        world.stop_agent(agent, place);
    }
    world.wait_idle();
}

#[test]
fn retomar_depois_do_reinicio_continua_do_trecho_sem_repetir_o_texto() {
    let world = world("claude");
    let place = world.card("Tela");
    world.start_turn(&place, ENDLESS_TASK);
    world.wait_saved(PARTIAL);

    let reopened = world.restarted();
    let interrupted = reopened.command("list_interrupted_runs", json!({}));
    assert_eq!(interrupted.as_array().map(Vec::len), Some(1), "{interrupted}");
    reopened.command("resume_interrupted_run", json!({ "id": interrupted[0]["id"] }));
    reopened.wait_idle();

    let expected = pairs(&[("user", ENDLESS_TASK), (AGENT, PARTIAL), (AGENT, RESUMING_NOTICE), (AGENT, OTHER)]);
    assert_eq!(reopened.texts(&place), expected);
    let told = format!("{AGENT} → user: {PARTIAL}");
    assert!(reopened.received().contains(&told), "a Retomada conta o que já foi dito: {}", reopened.received());
    world.stop(&place);
}

#[test]
fn sair_do_app_guarda_o_trecho_sem_esperar_a_gravacao_periodica() {
    let world = world("claude");
    let place = world.channel();
    world.start_turn(&place, DYING_TASK);
    crate::orchestrator::graceful_shutdown(world.app.handle(), &world.app.state::<AppState>());
    assert_eq!(world.saved_texts(), [PARTIAL.to_string()]);
    // A CLI falsa morre depois do Sair, como as do app: o turno acaba com erro e não pode apagar o que foi guardado.
    world.wait_idle();
    assert_eq!(world.saved_texts(), [PARTIAL.to_string()], "o fim do turno não apaga o que o Sair guardou");

    world.publish_interrupted();
    let recovered = world.texts(&place).into_iter().filter(|(_, text)| text == PARTIAL).count();
    assert_eq!(recovered, 1);
}

#[test]
fn turno_que_termina_falha_ou_e_parado_nao_deixa_trecho_guardado() {
    let world = world("claude");
    let place = world.card("Tela");

    world.steers(&place);
    assert!(world.saved_texts().is_empty(), "turno concluído");

    world.start_turn(&place, FAILING_TASK);
    world.wait_saved(PARTIAL);
    world.wait_idle();
    assert!(world.saved_texts().is_empty(), "turno com falha");

    world.start_turn(&place, ENDLESS_TASK);
    world.wait_saved(PARTIAL);
    world.stop(&place);
    assert!(world.saved_texts().is_empty(), "turno parado");

    let before = world.texts(&place);
    world.publish_interrupted();
    assert_eq!(world.texts(&place), before);
}
