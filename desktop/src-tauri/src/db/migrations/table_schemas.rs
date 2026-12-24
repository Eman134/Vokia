
// Pedido em andamento de um app que fechou não tem como terminar: ao abrir, vira interrompido para o usuário decidir.
pub(super) const RUNS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS orch_runs (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        agent TEXT NOT NULL,
        request TEXT NOT NULL,
        run_id INTEGER,
        item_id TEXT,
        state TEXT NOT NULL CHECK (state IN ('em_andamento','interrompido','retomado','concluido')),
        started_at INTEGER NOT NULL,
        ended_at INTEGER
    );
    CREATE INDEX IF NOT EXISTS orch_runs_by_project ON orch_runs(project_id, state);
";

// schema.sql só roda em banco novo: estas tabelas entram a cada abertura, sem tocar nas existentes.
pub(super) const PERMISSION_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS permission_denials (
        project_id INTEGER NOT NULL REFERENCES projects(id),
        tool TEXT NOT NULL,
        command TEXT NOT NULL,
        denied_count INTEGER NOT NULL DEFAULT 0,
        last_denied_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, tool, command)
    );
    CREATE TABLE IF NOT EXISTS permission_rules (
        project_id INTEGER NOT NULL REFERENCES projects(id),
        tool TEXT NOT NULL,
        command TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, tool, command)
    );
    CREATE TABLE IF NOT EXISTS permission_results (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id),
        agent TEXT NOT NULL,
        detail TEXT NOT NULL,
        outcome TEXT NOT NULL,
        created_at INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS permission_results_by_project ON permission_results(project_id, id);
";

// Plano como artefato: um por item (índice único) e critérios que os agentes marcam por MCP.
pub(super) const ARTIFACTS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS artifacts (
        project_id INTEGER NOT NULL,
        id TEXT NOT NULL,
        item_id TEXT NOT NULL,
        title TEXT NOT NULL,
        summary TEXT NOT NULL DEFAULT '',
        points TEXT NOT NULL DEFAULT '[]',
        estimate TEXT NOT NULL DEFAULT '',
        risks TEXT NOT NULL DEFAULT '[]',
        tags TEXT NOT NULL DEFAULT '[]',
        detail TEXT NOT NULL,
        author TEXT,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, id),
        FOREIGN KEY (project_id, item_id) REFERENCES backlog_items(project_id, id) ON DELETE CASCADE
    );
    CREATE UNIQUE INDEX IF NOT EXISTS artifacts_by_item ON artifacts(project_id, item_id);
    CREATE TABLE IF NOT EXISTS artifact_criteria (
        project_id INTEGER NOT NULL,
        artifact_id TEXT NOT NULL,
        id TEXT NOT NULL,
        position INTEGER NOT NULL,
        text TEXT NOT NULL,
        done INTEGER NOT NULL DEFAULT 0 CHECK (done IN (0,1)),
        blocked INTEGER NOT NULL DEFAULT 0 CHECK (blocked IN (0,1)),
        blocked_reason TEXT,
        PRIMARY KEY (project_id, artifact_id, id),
        FOREIGN KEY (project_id, artifact_id) REFERENCES artifacts(project_id, id) ON DELETE CASCADE
    );
";

// Documentos livres do projeto; o tipo e o limite de cada campo valem também no banco.
pub(super) const ARTIFACT_DOCUMENTS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS artifact_documents (
        project_id INTEGER NOT NULL,
        id TEXT NOT NULL,
        kind TEXT NOT NULL CHECK (kind IN ('documento','especificacao','checklist','arquitetura','decisao','arquivo','prototipo','link')),
        seq INTEGER NOT NULL,
        title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 200),
        summary TEXT NOT NULL DEFAULT '' CHECK (length(summary) <= 500),
        body TEXT NOT NULL DEFAULT '' CHECK (kind = 'prototipo' OR length(body) <= 100000),
        file_path TEXT,
        tags TEXT NOT NULL DEFAULT '[]',
        author TEXT,
        created_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, id),
        UNIQUE (project_id, kind, seq),
        FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
    );
";

// Uma execução por ciclo do card em andamento; a coluna do card abre e fecha (ver sync_task_executions).
pub(super) const TASK_EXECUTIONS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS task_executions (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        item_id TEXT NOT NULL,
        started_at INTEGER NOT NULL,
        ended_at INTEGER,
        outcome TEXT CHECK (outcome IS NULL OR outcome IN ('concluida','parada','falhou')),
        pause_requested INTEGER NOT NULL DEFAULT 0,
        error TEXT
    );
    CREATE INDEX IF NOT EXISTS task_executions_by_item ON task_executions(project_id, item_id, id);
";

// Decisões pedidas ao usuário sobrevivem ao fechamento do app: as abertas voltam à memória ao iniciar.
pub(super) const DECISIONS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS decisions (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        item_id TEXT,
        agent TEXT NOT NULL,
        kind TEXT NOT NULL,
        title TEXT NOT NULL,
        detail TEXT NOT NULL DEFAULT '',
        options TEXT NOT NULL DEFAULT '[]',
        request TEXT NOT NULL,
        channel_id INTEGER,
        created_at INTEGER NOT NULL,
        resolved_at INTEGER,
        answer TEXT
    );
    CREATE INDEX IF NOT EXISTS decisions_open ON decisions(resolved_at);
    CREATE INDEX IF NOT EXISTS decisions_by_item ON decisions(project_id, item_id);
";

pub(super) const SPRINTS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS sprints (
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        id TEXT NOT NULL,
        name TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 120),
        goal TEXT NOT NULL DEFAULT '' CHECK (length(goal) <= 1000),
        starts_at INTEGER,
        ends_at INTEGER,
        status TEXT NOT NULL DEFAULT 'planejada' CHECK (status IN ('planejada','ativa','encerrada')),
        created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
        updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
        PRIMARY KEY (project_id, id)
    );
    CREATE UNIQUE INDEX IF NOT EXISTS sprints_one_active ON sprints(project_id) WHERE status = 'ativa';
";

pub(super) const ATTACHMENTS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS attachments (
        project_id INTEGER NOT NULL,
        id TEXT NOT NULL,
        name TEXT NOT NULL,
        kind TEXT NOT NULL CHECK (kind IN ('image', 'pdf', 'file')),
        size INTEGER NOT NULL,
        path TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        sent_at INTEGER,
        PRIMARY KEY (project_id, id),
        FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
    );
";

pub(super) const QUEUED_REQUESTS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS queued_requests (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        to_agent TEXT NOT NULL,
        text TEXT NOT NULL,
        channel_id INTEGER,
        item_id TEXT,
        attachments TEXT NOT NULL DEFAULT '[]',
        position INTEGER NOT NULL,
        created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    );
    CREATE INDEX IF NOT EXISTS queued_requests_by_position ON queued_requests(position, id);
    CREATE TABLE IF NOT EXISTS flow_queue (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        agent TEXT NOT NULL,
        text TEXT NOT NULL,
        context_json TEXT NOT NULL,
        created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    );
    CREATE INDEX IF NOT EXISTS flow_queue_by_session ON flow_queue(project_id, agent, id);
";

// Métricas de uso desacopladas das conversas: sem FK para messages (ou projects), sobrevive a clear_messages e arquivamentos.
pub(super) const USAGE_RECORDS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS usage_records (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        occurred_at INTEGER NOT NULL,
        project_id INTEGER,
        card_id TEXT,
        agent_id TEXT NOT NULL,
        provider_id TEXT NOT NULL,
        model TEXT NOT NULL,
        origin TEXT NOT NULL CHECK (origin IN ('card','quick','triage','review','background')),
        input_tokens INTEGER NOT NULL DEFAULT 0,
        cached_input_tokens INTEGER NOT NULL DEFAULT 0,
        cache_write_tokens INTEGER NOT NULL DEFAULT 0,
        output_tokens INTEGER NOT NULL DEFAULT 0,
        thought_tokens INTEGER NOT NULL DEFAULT 0,
        cost_usd_estimated REAL,
        price_basis TEXT,
        is_fallback INTEGER NOT NULL DEFAULT 0 CHECK (is_fallback IN (0,1)),
        duration_ms INTEGER NOT NULL DEFAULT 0,
        prompt_id TEXT
    );
    CREATE INDEX IF NOT EXISTS usage_records_by_occurred_at ON usage_records(occurred_at);
    CREATE INDEX IF NOT EXISTS usage_records_by_provider ON usage_records(provider_id, occurred_at);
    CREATE INDEX IF NOT EXISTS usage_records_by_agent ON usage_records(agent_id, occurred_at);
    CREATE INDEX IF NOT EXISTS usage_records_by_project ON usage_records(project_id, occurred_at);
    CREATE UNIQUE INDEX IF NOT EXISTS usage_records_by_prompt_id ON usage_records(prompt_id) WHERE prompt_id IS NOT NULL;
";

// Etapas compactas de trabalho ([work steps]) por turno para passagem de contexto (handoff) e history_read.
pub(super) const TURN_WORK_STEPS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS turn_work_steps (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        agent TEXT NOT NULL,
        session_key TEXT NOT NULL,
        card_id TEXT,
        provider TEXT,
        block TEXT NOT NULL,
        step_count INTEGER NOT NULL DEFAULT 0,
        omitted_count INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL
    );
    CREATE INDEX IF NOT EXISTS turn_work_steps_by_session
        ON turn_work_steps(project_id, agent, session_key, created_at);
    CREATE INDEX IF NOT EXISTS turn_work_steps_by_card
        ON turn_work_steps(project_id, card_id, created_at)
        WHERE card_id IS NOT NULL;
";

pub(super) const PROJECT_CARD_SETTINGS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS project_card_settings (
        project_id INTEGER PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
        default_workspace_mode TEXT CHECK (default_workspace_mode IN ('worktree', 'local')),
        default_base_ref TEXT,
        close_issues_on_done INTEGER NOT NULL DEFAULT 0,
        linear_team_key TEXT
    );
";

// Sessões de CLI de cards que a instância deixou para atender outro: ao voltar ao card, retoma a conversa dele.
pub(super) const AGENT_CARD_SESSIONS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS agent_card_sessions (
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        agent TEXT NOT NULL,
        item_id TEXT NOT NULL,
        session_id TEXT NOT NULL,
        updated_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, agent, item_id)
    );
";

pub(super) const INBOX_ACKS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS inbox_acks (
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        kind TEXT NOT NULL CHECK (kind IN ('review', 'error')),
        reference TEXT NOT NULL,
        detail TEXT NOT NULL DEFAULT '',
        acked_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, kind, reference, detail)
    );
";
