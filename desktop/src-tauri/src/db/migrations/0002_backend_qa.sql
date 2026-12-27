-- Última situação do PR que já teve reação, para o observador não repetir a mesma a cada rodada.
CREATE TABLE pr_watch_state (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    item_id TEXT NOT NULL,
    signature TEXT NOT NULL,
    updated_at INTEGER NOT NULL,
    PRIMARY KEY (project_id, item_id)
);

ALTER TABLE learning_review_state ADD COLUMN last_reviewed_step_id INTEGER NOT NULL DEFAULT 0;
ALTER TABLE learning_review_state ADD COLUMN failed_attempts INTEGER NOT NULL DEFAULT 0;
ALTER TABLE learning_review_state ADD COLUMN retry_after INTEGER NOT NULL DEFAULT 0;

ALTER TABLE usage_records ADD COLUMN outcome TEXT NOT NULL DEFAULT 'ok' CHECK (outcome IN ('ok','failed','stopped'));
ALTER TABLE usage_records ADD COLUMN api_calls INTEGER;
ALTER TABLE usage_records ADD COLUMN tool_output_bytes INTEGER;

CREATE INDEX orch_events_by_created_at ON orch_events (created_at);
CREATE INDEX turn_work_steps_by_created_at ON turn_work_steps (created_at);
