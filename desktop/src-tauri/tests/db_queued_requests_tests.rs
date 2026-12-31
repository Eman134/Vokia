use crate::db::{Db, QueueScope};
use crate::events::Agent;
use crate::state::RequestContext;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static TEST_COUNTER: AtomicU64 = AtomicU64::new(0);

struct TempDir(PathBuf);

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn test_db() -> (TempDir, Db, i64) {
    let id = TEST_COUNTER.fetch_add(1, Ordering::Relaxed);
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-queued-requests-test-{}-{id}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let db = Db::open(&dir).unwrap();
    let project_id = {
        let conn = db.conn().unwrap();
        conn.execute(
            "INSERT INTO projects (name, path, selected) VALUES ('Vokia', ?1, 1)",
            [dir.to_str().unwrap()],
        )
        .unwrap();
        conn.last_insert_rowid()
    };
    (TempDir(dir), db, project_id)
}

#[test]
fn queued_requests_crud_and_reorder() {
    let (_dir, db, project_id) = test_db();
    let first = db
        .enqueue_queued_request(
            project_id,
            &Agent::from_stored("flint").unwrap(),
            "Primeiro pedido",
            Some(2),
            Some("010"),
            &["att-1".into()],
            true,
            Some("C:/repo-wt"),
        )
        .unwrap();
    let second = db
        .enqueue_queued_request(
            project_id,
            &Agent::from_stored("lumen").unwrap(),
            "Segundo pedido",
            None,
            None,
            &[],
            false,
            None,
        )
        .unwrap();

    let listed = db.list_queued_requests().unwrap();
    assert_eq!(listed, vec![first.clone(), second.clone()]);

    assert!(db.update_queued_request(first.id, "Primeiro editado", None).unwrap());
    assert!(!db.move_queued_request(second.id, "up", QueueScope::Conversation).unwrap());
    assert!(db.move_queued_request(second.id, "up", QueueScope::Project).unwrap());

    let reordered = db.list_queued_requests().unwrap();
    assert_eq!(reordered[0].id, second.id);
    assert_eq!(reordered[1].id, first.id);
    assert_eq!(reordered[1].text, "Primeiro editado");

    assert!(db.remove_queued_request(second.id).unwrap());
    let remaining = db.list_queued_requests().unwrap();
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].id, first.id);
}

#[test]
fn flow_queue_persists_and_clears() {
    let (_dir, db, project_id) = test_db();
    let mut ctx = RequestContext::new(Some(7), Some("042".into()), Some(3));
    ctx.attachments = vec!["a.png".into()];
    let id1 = db
        .enqueue_flow_job(
            project_id,
            &Agent::from_stored("flint").unwrap(),
            "Job 1",
            &ctx,
        )
        .unwrap();
    let id2 = db
        .enqueue_flow_job(
            project_id,
            &Agent::from_stored("flint").unwrap(),
            "Job 2",
            &RequestContext::default(),
        )
        .unwrap();

    let jobs = db.list_flow_queue().unwrap();
    assert_eq!(jobs.len(), 2);
    assert_eq!(jobs[0].id, id1);
    assert_eq!(jobs[0].text, "Job 1");
    assert_eq!(jobs[0].context.item_id.as_deref(), Some("042"));
    assert_eq!(jobs[0].context.attachments, vec!["a.png"]);
    assert_eq!(jobs[1].id, id2);

    db.remove_flow_job(id1).unwrap();
    assert_eq!(db.list_flow_queue().unwrap().len(), 1);

    db.clear_flow_queue_for_session(project_id, &Agent::from_stored("flint").unwrap())
        .unwrap();
    assert!(db.list_flow_queue().unwrap().is_empty());
}
