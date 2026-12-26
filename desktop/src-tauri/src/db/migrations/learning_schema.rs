
// Separada de LEARNING_SCHEMA, que só roda na v20: bancos já além dela nunca receberiam a tabela.
pub(super) const MEMORY_EVIDENCE_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS memory_evidence (
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        memory_id TEXT NOT NULL,
        path TEXT NOT NULL,
        content_hash TEXT NOT NULL,
        recorded_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, memory_id, path)
    );
";

// Congelada: só a v20 a executa, então uma mudança aqui não chega a quem já migrou. Mude com uma migração nova.
// Memórias duráveis do projeto e fila de sugestões de aprendizado (098, 100, 103).
pub(super) const LEARNING_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS project_memories (
        id TEXT NOT NULL,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        fact TEXT NOT NULL,
        source TEXT NOT NULL DEFAULT 'review',
        origin_type TEXT NOT NULL DEFAULT 'review' CHECK (origin_type IN ('manual','pinned','review','auto')),
        pinned INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0,1)),
        author TEXT,
        valid_from INTEGER,
        valid_until INTEGER,
        superseded_by TEXT,
        wing TEXT,
        room TEXT,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, id)
    );
    CREATE INDEX IF NOT EXISTS project_memories_by_project
        ON project_memories(project_id, updated_at DESC);

    CREATE TABLE IF NOT EXISTS memory_edges (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        source_node TEXT NOT NULL,
        target_node TEXT NOT NULL,
        relation TEXT NOT NULL,
        weight INTEGER NOT NULL DEFAULT 1,
        confidence REAL NOT NULL DEFAULT 0.5,
        valid_until INTEGER,
        created_at INTEGER NOT NULL,
        UNIQUE(project_id, source_node, target_node, relation)
    );
    CREATE INDEX IF NOT EXISTS memory_edges_by_project
        ON memory_edges(project_id, source_node);

    CREATE TABLE IF NOT EXISTS orchestration_events (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        event_type TEXT NOT NULL,
        agent TEXT,
        item_id TEXT,
        payload_json TEXT NOT NULL DEFAULT '{}',
        created_at INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS orchestration_events_by_project
        ON orchestration_events(project_id, created_at DESC);

    CREATE TABLE IF NOT EXISTS learning_suggestions (
        id TEXT PRIMARY KEY,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        kind TEXT NOT NULL CHECK (kind IN ('memory','skill')),
        operation TEXT NOT NULL CHECK (operation IN ('add','update','forget','create')),
        status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','applied','dismissed')),
        target_memory_id TEXT,
        skill_slug TEXT,
        skill_scope TEXT NOT NULL DEFAULT 'project' CHECK (skill_scope IN ('project','global')),
        title TEXT NOT NULL,
        content TEXT NOT NULL,
        previous_content TEXT,
        rationale TEXT NOT NULL DEFAULT '',
        source_agent TEXT,
        source_card_id TEXT,
        provider_id TEXT,
        model TEXT,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        resolved_at INTEGER
    );
    CREATE INDEX IF NOT EXISTS learning_suggestions_by_project_status
        ON learning_suggestions(project_id, status, created_at DESC);

    CREATE TABLE IF NOT EXISTS learning_review_state (
        project_id INTEGER PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
        last_reviewed_message_id INTEGER NOT NULL DEFAULT 0,
        turns_since_review INTEGER NOT NULL DEFAULT 0,
        last_turn_at INTEGER NOT NULL DEFAULT 0,
        last_review_at INTEGER NOT NULL DEFAULT 0
    );
";
