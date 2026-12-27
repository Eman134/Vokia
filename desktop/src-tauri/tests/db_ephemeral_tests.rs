use std::fs;
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use super::{EphemeralMember, NewEphemeralRoom};
use crate::db::connection::Db;
use crate::db::NewProject;

const DEADLOCK_TIMEOUT: Duration = Duration::from_secs(10);

#[test]
fn gravar_uma_sala_devolve_o_registro_sem_travar_o_banco() {
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-ephemeral-test-{}", std::process::id()));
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
                reasoning_effort: None,
            })
            .expect("criar");
        let argo = EphemeralMember {
            project_id: None,
            agent_id: "argo".into(),
            agent_name: Some("Argo".into()),
            avatar: None,
        };
        let updated = db
            .update_ephemeral_room_members(&room.id, "chat", &[argo], None, None, None)
            .expect("trocar responsável");
        assert_eq!(updated.members[0].agent_id, "argo");
        let model_updated = db
            .update_ephemeral_room_model(&room.id, Some("claude"), Some("opus"), Some("medium"))
            .expect("trocar modelo");
        assert_eq!(model_updated.model.as_deref(), Some("opus"));
        assert_eq!(model_updated.reasoning_effort.as_deref(), Some("medium"));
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

#[test]
fn threads_criadas_em_seguida_viram_cards_com_ids_proprios() {
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-ephemeral-promote-test-{}", std::process::id()));
    let db = Db::open(&dir).expect("o banco de teste deveria abrir");
    let project = db
        .insert_project(&NewProject {
            name: "loja",
            symbol: "folder",
            description: "",
            path: "C:/projetos/loja",
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto")
        .id;
    let promoted: Vec<String> = ["Moeda da loja", "Cor da loja"]
        .into_iter()
        .map(|title| {
            let room = db
                .create_ephemeral_room(&NewEphemeralRoom {
                    kind: "chat".into(),
                    title: title.into(),
                    project_id: Some(project),
                    members: Vec::new(),
                    instructions: String::new(),
                    auto_cleanup_hours: None,
                    is_temporary: true,
                    provider_id: None,
                    model: None,
                    reasoning_effort: None,
                })
                .expect("criar");
            db.promote_ephemeral_room(&room.id, project, "task", title)
                .expect("virar card")
                .item_id
                .expect("id do card")
        })
        .collect();

    assert_ne!(promoted[0], promoted[1]);
    let titles: Vec<String> = promoted.iter().map(|id| db.read_card(project, id).expect("card").title).collect();
    drop(db);
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(titles, ["Moeda da loja", "Cor da loja"]);
}

#[test]
fn ephemeral_runs_recover_on_reopen_and_take_is_atomic() {
    use crate::db::{InFlightEphemeralTurn, EPHEMERAL_RUN_INTERRUPTED, EPHEMERAL_RUN_RUNNING};

    let dir = crate::test_dirs::temp_dir().join(format!("vokia-ephemeral-runs-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let room_id = {
        let db = Db::open(&dir).expect("abrir banco 1");
        let room = db
            .create_ephemeral_room(&NewEphemeralRoom {
                kind: "chat".into(),
                title: "Thread livre".into(),
                project_id: None,
                members: Vec::new(),
                instructions: String::new(),
                auto_cleanup_hours: None,
                is_temporary: true,
                provider_id: Some("claude".into()),
                model: Some("opus".into()),
                reasoning_effort: None,
            })
            .expect("criar sala");
        db.upsert_ephemeral_run(
            &InFlightEphemeralTurn {
                room_id: room.id.clone(),
                text: "Abrir PR".into(),
                cwd_override: None,
                execution_mode: None,
                agent_id: Some("claude".into()),
                agent_name: Some("Claude".into()),
                provider_id: Some("claude".into()),
                model: Some("opus".into()),
                started_at: 1_700_000_000_000,
            },
            EPHEMERAL_RUN_RUNNING,
        )
        .expect("gravar run ativo");
        assert_eq!(db.list_ephemeral_runs(EPHEMERAL_RUN_RUNNING).unwrap().len(), 1);
        room.id
    };

    // Reabrir o banco simula crash/restart: o recovery converte em_andamento -> interrompido.
    let db = Db::open(&dir).expect("abrir banco 2");
    assert_eq!(db.list_ephemeral_runs(EPHEMERAL_RUN_RUNNING).unwrap().len(), 0);
    let interrupted = db.list_ephemeral_runs(EPHEMERAL_RUN_INTERRUPTED).unwrap();
    assert_eq!(interrupted.len(), 1);
    assert_eq!(interrupted[0].room_id, room_id);
    assert_eq!(interrupted[0].text, "Abrir PR");

    let taken = db.take_interrupted_ephemeral_run(&room_id).unwrap();
    assert!(taken.is_some());
    assert!(db.take_interrupted_ephemeral_run(&room_id).unwrap().is_none());

    drop(db);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn conversa_concluida_persiste_apos_reabrir_o_banco_e_pode_ser_reaberta() {
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-ephemeral-concluded-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let room_id = {
        let db = Db::open(&dir).expect("abrir banco 1");
        let draft: NewEphemeralRoom =
            serde_json::from_value(serde_json::json!({ "kind": "chat", "title": "Feita", "autoCleanupHours": 1 })).unwrap();
        let room = db.create_ephemeral_room(&draft).expect("criar sala");
        assert!(!room.is_concluded);
        let concluded = db.set_ephemeral_room_concluded(&room.id, true).expect("concluir");
        assert!(concluded.is_concluded && !concluded.is_temporary);
        room.id
    };

    let db = Db::open(&dir).expect("abrir banco 2");
    assert!(db.cleanup_expired_ephemeral_rooms(i64::MAX).unwrap().is_empty());
    assert!(db.list_ephemeral_rooms().unwrap()[0].is_concluded);
    assert!(!db.set_ephemeral_room_concluded(&room_id, false).unwrap().is_concluded);
    assert!(db.set_ephemeral_room_concluded("inexistente", true).is_err());

    drop(db);
    let _ = fs::remove_dir_all(&dir);
}
