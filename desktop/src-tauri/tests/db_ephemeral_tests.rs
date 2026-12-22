use std::fs;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::{EphemeralMember, NewEphemeralRoom};
use crate::db::connection::Db;

const DEADLOCK_TIMEOUT: Duration = Duration::from_secs(10);

#[test]
fn gravar_uma_sala_devolve_o_registro_sem_travar_o_banco() {
    let dir = std::env::temp_dir().join(format!("vokia-ephemeral-test-{}", std::process::id()));
    let (done, finished) = mpsc::channel();
    let worker_dir = dir.clone();
    thread::spawn(move || {
        let db = Db::open(&worker_dir).expect("o banco de teste deveria abrir");
        let room = db
            .create_ephemeral_room(&NewEphemeralRoom {
                kind: "chat".into(),
                title: String::new(),
                project_id: None,
                members: Vec::new(),
                instructions: String::new(),
                auto_cleanup_hours: None,
                is_temporary: true,
                provider_id: None,
                model: None,
            })
            .expect("criar");
        let argo = EphemeralMember {
            project_id: None,
            agent_id: "argo".into(),
            agent_name: Some("Argo".into()),
            avatar: None,
        };
        let updated = db
            .update_ephemeral_room_members(&room.id, "chat", &[argo], None, None)
            .expect("trocar responsável");
        assert_eq!(updated.members[0].agent_id, "argo");
        db.update_ephemeral_room_model(&room.id, Some("claude"), None)
            .expect("trocar modelo");
        db.update_ephemeral_room_project(&room.id, None)
            .expect("trocar projeto");
        db.set_ephemeral_room_temporary(&room.id, true, Some(1))
            .expect("marcar temporária");
        db.save_ephemeral_room(&room.id).expect("salvar");
        done.send(()).expect("avisar o fim");
    });
    let result = finished.recv_timeout(DEADLOCK_TIMEOUT);
    let _ = fs::remove_dir_all(&dir);
    result.expect("a gravação da sala travou ou falhou");
}
