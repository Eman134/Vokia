// Falhas cobertas: thread como "Nova thread" enquanto o agente responde; primeiro turno que falha deixando a thread sem
// nome para sempre; título provisório carregando menção ou anexo; título do agente não substituindo o provisório, também
// na nova tentativa; nome dado pelo usuário sendo sobrescrito.
use std::sync::{Arc, Mutex};
use std::time::Instant;

use serde_json::Value;
use tauri::Listener;

use super::{db, message, world, World, BACKUP_MODEL, BROKEN, SLOW, STOP_DEADLINE, TITLED, TITLED_REPLY};
use crate::attachments;
use crate::commands::ephemeral::turn::execute_ephemeral_turn;
use crate::commands::ephemeral::EPHEMERAL_ROOM_RENAMED_EVENT;
use crate::db::EphemeralRoom;
use crate::mcp::support::run;
use crate::orchestrator::ephemeral_runtime::stop_ephemeral_turn;

impl World {
    fn unnamed_room(&self, members: &[&str]) -> EphemeralRoom {
        let room = self.room(members);
        db(&self.app).rename_ephemeral_room(&room.id, "Nova thread").unwrap()
    }

    fn title(&self, room: &EphemeralRoom) -> String {
        db(&self.app).read_ephemeral_room(&room.id).unwrap().unwrap().title
    }

    fn send(&self, room: &EphemeralRoom, text: &str) -> Option<String> {
        run(execute_ephemeral_turn(self.app.handle(), message(room, text), None)).unwrap().room_title
    }
}

#[test]
fn thread_ganha_o_nome_do_pedido_antes_de_o_agente_responder() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, SLOW);
    let room = world.unnamed_room(&["flint"]);
    let announced = Arc::new(Mutex::new(Vec::<String>::new()));
    let sink = Arc::clone(&announced);
    world.app.listen(EPHEMERAL_ROOM_RENAMED_EVENT, move |event| {
        let payload: Value = serde_json::from_str(event.payload()).unwrap();
        sink.lock().unwrap().push(payload["title"].as_str().unwrap().to_string());
    });

    let (app, turn) = (world.app.handle().clone(), message(&room, "@flint revise as notas da versão"));
    let running = std::thread::spawn(move || run(execute_ephemeral_turn(&app, turn, None)));
    let waited = Instant::now();
    while world.turns().is_empty() {
        assert!(waited.elapsed() < STOP_DEADLINE, "o turno não começou");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }

    assert_eq!(world.title(&room), "revise as notas da versão");
    assert_eq!(*announced.lock().unwrap(), ["revise as notas da versão"]);
    stop_ephemeral_turn(&room.id);
    let _ = running.join().unwrap();
}

#[test]
fn turno_que_falha_deixa_nome_e_a_nova_tentativa_recebe_o_titulo_do_agente() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, BROKEN);
    let room = world.unnamed_room(&["flint"]);

    world.send(&room, "@flint revise as notas");
    assert_eq!(world.title(&room), "revise as notas");

    world.agent("flint", BACKUP_MODEL, TITLED);
    let returned = world.send(&room, "@flint tente de novo");

    assert_eq!(world.title(&room), TITLED_REPLY);
    assert_eq!(returned.as_deref(), Some(TITLED_REPLY));
}

#[test]
fn nome_dado_pelo_usuario_nao_e_sobrescrito() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, TITLED);
    let room = world.room(&["flint"]);

    world.send(&room, "@flint revise as notas");

    assert_eq!(world.title(&room), "Assunto");
}

#[test]
fn nome_provisorio_ignora_mencao_citacao_e_anexo() {
    let world = world();
    world.agent("flint", BACKUP_MODEL, BROKEN);
    let file = attachments::save_bytes(db(&world.app), &world.dir, world.project, "tela.png", b"imagem").unwrap();
    let cases = [
        ("> trecho citado\n\n@flint [tela.png]Ajuste o botão", "Ajuste o botão"),
        ("@flint [tela.png]", "tela.png"),
        (
            "@flint Quando começar uma thread ou task, identificar o contexto pelo pedido",
            "Quando começar uma thread ou task, identificar…",
        ),
    ];

    for (text, expected) in cases {
        let room = world.unnamed_room(&["flint"]);
        world.send(&room, &attachments::append_block(text, std::slice::from_ref(&file)));
        assert_eq!(world.title(&room), expected, "{text}");
    }
}
