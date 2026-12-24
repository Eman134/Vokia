use rusqlite::Transaction;

pub(super) fn migrate_v57_task_card_updates(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS task_card_updates (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             execution_id INTEGER NOT NULL REFERENCES task_executions(id) ON DELETE CASCADE,
             sent_at INTEGER NOT NULL,
             agent TEXT NOT NULL,
             moment TEXT NOT NULL,
             criteria_done INTEGER NOT NULL,
             stages_done INTEGER NOT NULL,
             face TEXT NOT NULL
         );
         CREATE INDEX IF NOT EXISTS task_card_updates_by_execution ON task_card_updates(execution_id, id);",
    )
}
