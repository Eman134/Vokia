-- Trecho do turno em andamento num card ou canal: se o app fechar no meio, vira mensagem na próxima abertura.
CREATE TABLE live_segments (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    agent TEXT NOT NULL,
    item_id TEXT,
    channel_id INTEGER,
    partial_text TEXT NOT NULL,
    partial_activity TEXT,
    updated_at INTEGER NOT NULL
);

-- Canal do pedido, para a Retomada responder onde ele foi feito; registro antigo fica sem canal (#geral).
ALTER TABLE orch_runs ADD COLUMN channel_id INTEGER;
