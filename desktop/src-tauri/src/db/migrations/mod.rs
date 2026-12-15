use rusqlite::{Connection, OptionalExtension, Transaction};

use crate::agents::AGENT_ID_RENAMES;
use crate::plan_proposal::parse_proposal;

use super::artifacts::replace_artifact;
use super::backlog::{parse_activity_timestamp_ms, refresh_children, Activity};
use super::orchestration::{FLOW_END, FLOW_START, INSERT_EDGE_SQL};

const SCHEMA: &str = include_str!("schema.sql");

// Versão gravada em schema_version para um banco novo criado a partir de schema.sql.
const BASELINE_VERSION: i64 = 19;

// Ember orquestra e não ocupa time nem camada: o que sobrou dele nos dados sai, e o líder volta ao padrão.
const ORCHESTRATOR_OUT_OF_TEAMS_SQL: &str = "
    DELETE FROM orch_flow_edges WHERE from_node = 'ember' OR to_node = 'ember';
    DELETE FROM orch_placements WHERE agent_id = 'ember';
    UPDATE orch_teams SET leader_agent = NULL WHERE leader_agent = 'ember';
    UPDATE orch_settings SET leader_agent = 'axiom' WHERE leader_agent = 'ember';
";

// Roda a cada abertura: só mexe em linhas que ainda guardam o id antigo, então repetir não muda nada.
fn legacy_agent_sql() -> String {
    let renames: String = AGENT_ID_RENAMES
        .iter()
        .map(|(old, new)| rename_agent_sql(old, new))
        .collect();
    renames + ORCHESTRATOR_OUT_OF_TEAMS_SQL
}

fn rename_agent_sql(old: &str, new: &str) -> String {
    format!(
        "
    UPDATE messages SET from_agent = '{new}' WHERE from_agent = '{old}';
    UPDATE messages SET to_agent = '{new}' WHERE to_agent = '{old}';
    UPDATE agent_pauses SET agent = '{new}' WHERE agent = '{old}';
    UPDATE agent_sessions SET agent = '{new}' WHERE agent = '{old}';
    UPDATE item_plans SET agent = '{new}' WHERE agent = '{old}';
    UPDATE orch_runs SET agent = '{new}' WHERE agent = '{old}';
    UPDATE orch_settings SET leader_agent = '{new}' WHERE leader_agent = '{old}';
    UPDATE orch_teams SET leader_agent = '{new}' WHERE leader_agent = '{old}';
    UPDATE orch_placements SET agent_id = '{new}' WHERE agent_id = '{old}';
    UPDATE orch_flow_edges SET from_node = '{new}' WHERE from_node = '{old}';
    UPDATE orch_flow_edges SET to_node = '{new}' WHERE to_node = '{old}';
    UPDATE queued_requests SET to_agent = '{new}' WHERE to_agent = '{old}';
    UPDATE flow_queue SET agent = '{new}' WHERE agent = '{old}';
    UPDATE orch_handoffs SET from_agent = '{new}' WHERE from_agent = '{old}';
    UPDATE orch_handoffs SET to_agent = '{new}' WHERE to_agent = '{old}';
    UPDATE backlog_items SET who = '{new}' WHERE who = '{old}';
    UPDATE backlog_items SET \"by\" = '{new}' WHERE \"by\" = '{old}';
    UPDATE backlog_items SET tasks = (
        SELECT json_group_array(json(CASE WHEN json_extract(value, '$.who') = '{old}' THEN json_set(value, '$.who', '{new}') ELSE value END)) FROM json_each(backlog_items.tasks)
    ) WHERE EXISTS (SELECT 1 FROM json_each(backlog_items.tasks) WHERE json_extract(value, '$.who') = '{old}');
    UPDATE channels SET members = (
        SELECT json_group_array(CASE WHEN value = '{old}' THEN '{new}' ELSE value END) FROM json_each(channels.members)
    ) WHERE EXISTS (SELECT 1 FROM json_each(channels.members) WHERE value = '{old}');
    UPDATE usage_records SET agent_id = '{new}' WHERE agent_id = '{old}';
    UPDATE turn_work_steps SET agent = '{new}' WHERE agent = '{old}';
"
    )
}

// Pedido em andamento de um app que fechou não tem como terminar: ao abrir, vira interrompido para o usuário decidir.
const RUNS_SCHEMA: &str = "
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
const PERMISSION_SCHEMA: &str = "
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
";

// Plano como artefato: um por item (índice único) e critérios que os agentes marcam por MCP.
const ARTIFACTS_SCHEMA: &str = "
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
const ARTIFACT_DOCUMENTS_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS artifact_documents (
        project_id INTEGER NOT NULL,
        id TEXT NOT NULL,
        kind TEXT NOT NULL CHECK (kind IN ('documento','especificacao','checklist','arquitetura','decisao','arquivo')),
        seq INTEGER NOT NULL,
        title TEXT NOT NULL CHECK (length(trim(title)) BETWEEN 1 AND 200),
        summary TEXT NOT NULL DEFAULT '' CHECK (length(summary) <= 500),
        body TEXT NOT NULL DEFAULT '' CHECK (length(body) <= 100000),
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
const TASK_EXECUTIONS_SCHEMA: &str = "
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
const DECISIONS_SCHEMA: &str = "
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

const SPRINTS_SCHEMA: &str = "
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

const ATTACHMENTS_SCHEMA: &str = "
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

const QUEUED_REQUESTS_SCHEMA: &str = "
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
const USAGE_RECORDS_SCHEMA: &str = "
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
const TURN_WORK_STEPS_SCHEMA: &str = "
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

// Memórias duráveis do projeto e fila de sugestões de aprendizado (098, 100, 103).
const LEARNING_SCHEMA: &str = "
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

    CREATE TABLE IF NOT EXISTS memory_evidence (
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        memory_id TEXT NOT NULL,
        path TEXT NOT NULL,
        content_hash TEXT NOT NULL,
        recorded_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, memory_id, path)
    );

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

// Planos antigos viram artefato, mas não ganham etapas: o item pode já ter sido executado (P3).
const PLANS_WITHOUT_ARTIFACT_SQL: &str = "SELECT saved.project_id, saved.item_id, saved.text, saved.agent, card.title \
    FROM item_plans AS saved \
    JOIN backlog_items AS card ON card.project_id = saved.project_id AND card.id = saved.item_id \
    WHERE trim(COALESCE(saved.text, '')) <> '' AND NOT EXISTS (SELECT 1 FROM artifacts AS artifact \
        WHERE artifact.project_id = saved.project_id AND artifact.item_id = saved.item_id)";

// CASE em cascata: json_type falha em JSON inválido, e só a primeira condição verdadeira é avaliada.
const VALID_TASKS: &str = "CASE WHEN NOT json_valid(item.tasks) THEN '[]' \
    WHEN json_type(item.tasks) = 'array' THEN item.tasks ELSE '[]' END";

const MICRO_TASK_PARENTS_SQL: &str = "SELECT item.project_id, item.id FROM backlog_items AS item \
    WHERE json_array_length({tasks}) > 0";

const MICRO_TASK_CARDS_SQL: &str = "INSERT INTO backlog_items (project_id, id, title, \"type\", state, \
        parent, description, who, \"by\", is_new, \"column\", origin, position) \
    SELECT item.project_id, \
        'micro-' || item.id || '.' || (task.key + 1), \
        json_extract(task.value, '$.title'), \
        item.\"type\", 'vazio', item.id, \
        NULLIF(trim(COALESCE(json_extract(task.value, '$.script.context'), '')), ''), \
        COALESCE(json_extract(task.value, '$.who'), item.who), \
        COALESCE(json_extract(task.value, '$.who'), item.who), \
        0, \
        CASE json_extract(task.value, '$.status') \
            WHEN 'ready' THEN 'Ready' WHEN 'em andamento' THEN 'In progress' \
            WHEN 'em revisão' THEN 'In review' WHEN 'feito' THEN 'Done' ELSE 'Backlog' END, \
        'agente', \
        (SELECT COALESCE(MAX(last.position), 0) FROM backlog_items AS last WHERE last.project_id = item.project_id) \
            + ROW_NUMBER() OVER (PARTITION BY item.project_id ORDER BY item.position, task.key) \
    FROM backlog_items AS item, json_each({tasks}) AS task \
    WHERE trim(COALESCE(json_extract(task.value, '$.title'), '')) <> '' \
    ON CONFLICT(project_id, id) DO NOTHING";

const CLEAR_MICRO_TASKS_SQL: &str = "UPDATE backlog_items AS item SET tasks = '[]' \
    WHERE json_array_length({tasks}) > 0";

// Fluxo por agente dentro do time: cada seta liga dois agentes do mesmo time, ou o início a um agente, ou um agente ao fim.
// A seta de início é única por time e o líder do time é o destino dela.
const FLOW_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS orch_flow_edges (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        team_id TEXT NOT NULL REFERENCES orch_teams(id) ON DELETE CASCADE,
        from_node TEXT NOT NULL,
        to_node TEXT NOT NULL,
        link TEXT NOT NULL DEFAULT 'fluxo' CHECK (link IN ('fluxo','comunicacao')),
        sync_mode TEXT NOT NULL DEFAULT 'sincrona' CHECK (sync_mode IN ('sincrona','assincrona')),
        when_event TEXT NOT NULL CHECK (when_event IN ('plano_aprovado','tarefa_concluida','revisao_reprovou','testes_falharam','revisao_aprovou','pedido_de_ajuda')),
        is_default INTEGER NOT NULL DEFAULT 0 CHECK (is_default IN (0,1)),
        action TEXT NOT NULL CHECK (action IN ('delegar','devolver','escalar','consultar')),
        kind TEXT NOT NULL CHECK (kind IN ('planejar','implementar','testar','revisar','pesquisar')),
        turn_limit INTEGER CHECK (turn_limit IS NULL OR turn_limit BETWEEN 1 AND 50),
        curve REAL NOT NULL DEFAULT 0,
        position INTEGER NOT NULL,
        CHECK (from_node <> to_node),
        CHECK (to_node <> '{start}'),
        CHECK (from_node <> '{end}'),
        CHECK ((action = 'escalar') = (to_node = '{end}')),
        UNIQUE (team_id, from_node, to_node)
    );
    CREATE UNIQUE INDEX IF NOT EXISTS orch_flow_start ON orch_flow_edges(team_id) WHERE from_node = '{start}';
    CREATE TABLE IF NOT EXISTS orch_flow_gateways (
        id TEXT PRIMARY KEY CHECK (id LIKE 'gw-%'),
        team_id TEXT NOT NULL REFERENCES orch_teams(id) ON DELETE CASCADE,
        kind TEXT NOT NULL CHECK (kind IN ('paralelo','exclusivo')),
        pos_x REAL NOT NULL,
        pos_y REAL NOT NULL
    );
";

// Cada agente posicionado na camada de origem da regra manda para cada agente da camada de destino no mesmo time;
// destino "voce" vira o fim; devolver leva o limite da regra. A regra em paralelo com 2 ou mais destinos no time
// não entra aqui: ela vira um gateway paralelo em migrate_parallel_rules.
const FLOW_FROM_RULES_SQL: &str = "
    INSERT INTO orch_flow_edges (team_id, from_node, to_node, link, sync_mode, when_event, is_default,
        action, kind, turn_limit, curve, position)
        SELECT a.team_id, a.agent_id, CASE WHEN r.to_layer = 'voce' THEN '{end}' ELSE b.agent_id END,
            'fluxo', 'sincrona',
            r.when_event, 0, r.action, r.kind,
            CASE WHEN r.action = 'devolver' THEN r.return_limit END, 0,
            ROW_NUMBER() OVER (PARTITION BY a.team_id ORDER BY r.position, a.agent_id, b.agent_id) - 1
        FROM orch_rules r
        JOIN orch_placements a ON a.layer_id = r.from_layer
        LEFT JOIN orch_placements b ON b.layer_id = r.to_layer AND b.team_id = a.team_id
        WHERE (r.to_layer = 'voce' OR b.agent_id IS NOT NULL)
          AND NOT (r.exec_mode = 'paralelo' AND r.to_layer <> 'voce'
               AND (SELECT COUNT(*) FROM orch_placements d
                    WHERE d.layer_id = r.to_layer AND d.team_id = a.team_id) >= 2);
";

// Líder e início andam juntos: só o líder que está posicionado no próprio time ganha a seta de início.
const FLOW_START_FROM_LEADERS_SQL: &str = "
    INSERT INTO orch_flow_edges (team_id, from_node, to_node, when_event, action, kind, position)
        SELECT t.id, '{start}', t.leader_agent, 'plano_aprovado', 'delegar', 'planejar',
            (SELECT COALESCE(MAX(e.position) + 1, 0) FROM orch_flow_edges e WHERE e.team_id = t.id)
        FROM orch_teams t
        WHERE t.leader_agent IS NOT NULL
          AND EXISTS (SELECT 1 FROM orch_placements p WHERE p.team_id = t.id AND p.agent_id = t.leader_agent);
";

// Grade da tela: y por ordem da camada (120 + 150 por camada) e x em passos de 268 a partir de 300 entre os agentes do time na camada.
const FLOW_POSITIONS_SQL: &str = "
    UPDATE orch_placements SET
        pos_y = 120.0 + 150.0 * (
            SELECT COUNT(*) FROM orch_layers own, orch_layers other
            WHERE own.id = orch_placements.layer_id
              AND (other.position < own.position OR (other.position = own.position AND other.id < own.id))),
        pos_x = MIN(300.0 + 268.0 * (SELECT COUNT(*) FROM orch_placements p WHERE p.team_id = orch_placements.team_id
                AND p.layer_id = orch_placements.layer_id AND p.agent_id < orch_placements.agent_id), 1484.0);
";

// Etapa atual de cada task com card: o nó (agente) e a camada onde ela está, e se o líder julgou o fluxo completo ou reduzido.
// `updated_at` é o último movimento; a task parada é a que está 'em_andamento' há mais tempo sem voltar à tela.
const TASK_STAGE_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS orch_task_stages (
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        item_id TEXT NOT NULL,
        agent TEXT NOT NULL,
        layer_id TEXT,
        edge_id INTEGER,
        flow_mode TEXT CHECK (flow_mode IS NULL OR flow_mode IN ('completo','reduzido')),
        state TEXT NOT NULL CHECK (state IN ('em_andamento','aguardando','escalada','concluida')),
        retries INTEGER NOT NULL DEFAULT 0 CHECK (retries >= 0),
        updated_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, item_id)
    );
";

const HAS_COLUMN: &str = "SELECT COUNT(*) FROM pragma_table_info(?1) WHERE name = ?2";

// orch_rules só existe aqui para migrar: o banco por projeto ainda a tem, e a migração do fluxo a lê antes de apagá-la.
const ORCH_RULES_SCHEMA: &str = "
    CREATE TABLE IF NOT EXISTS orch_rules (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        from_layer TEXT NOT NULL REFERENCES orch_layers(id) ON DELETE CASCADE,
        to_layer TEXT NOT NULL,
        when_event TEXT NOT NULL,
        action TEXT NOT NULL,
        kind TEXT NOT NULL,
        exec_mode TEXT NOT NULL,
        return_limit INTEGER NOT NULL,
        position INTEGER NOT NULL,
        UNIQUE (from_layer, to_layer)
    );
";

const ORCH_TABLES: [&str; 5] = [
    "orch_settings",
    "orch_layers",
    "orch_teams",
    "orch_placements",
    "orch_rules",
];

// Projeto de origem da orquestração global: o selecionado, senão o fixado, senão o menor id; os demais são descartados.
const ORCH_SOURCE_PROJECT_SQL: &str = "
    SELECT s.project_id FROM orch_settings s JOIN projects p ON p.id = s.project_id
    ORDER BY p.selected DESC, p.pinned DESC, p.id LIMIT 1
";

// Ember não ocupa posição nem lidera: o que o dado antigo guardava dele não é copiado.
const ORCH_COPY_SQL: &str = "
    INSERT INTO orch_settings (id, enforcement, leader_agent, step_mode, human_gate, max_parallel,
        pair_turn_limit, task_turn_limit, worktree_policy)
        SELECT 1, enforcement, CASE WHEN leader_agent = 'ember' THEN 'axiom' ELSE leader_agent END,
            step_mode, human_gate, max_parallel, pair_turn_limit, task_turn_limit, worktree_policy
        FROM orch_settings_legacy WHERE project_id = {project_id};
    INSERT INTO orch_layers (id, name, description, position, kind, instructions)
        SELECT id, name, description, position, kind, instructions
        FROM orch_layers_legacy WHERE project_id = {project_id};
    INSERT INTO orch_teams (id, name, position, leader_agent)
        SELECT id, name, position, CASE WHEN leader_agent = 'ember' THEN NULL ELSE leader_agent END
        FROM orch_teams_legacy WHERE project_id = {project_id};
    INSERT INTO orch_placements (agent_id, team_id, layer_id, instructions, max_instances)
        SELECT agent_id, team_id, layer_id, instructions, max_instances
        FROM orch_placements_legacy WHERE project_id = {project_id} AND agent_id <> 'ember';
    INSERT INTO orch_rules (id, from_layer, to_layer, when_event, action, kind, exec_mode, return_limit, position)
        SELECT id, from_layer, to_layer, when_event, action, kind, exec_mode, return_limit, position
        FROM orch_rules_legacy WHERE project_id = {project_id};
";

// Banco de versão anterior guarda a orquestração por projeto. A reconstrução roda só enquanto a coluna existir,
// então reabrir o app não repete nada. schema.sql recria as tabelas globais porque os nomes ficam livres.
fn make_orchestration_global(tx: &Transaction) -> rusqlite::Result<()> {
    let per_project: i64 =
        tx.query_row(HAS_COLUMN, ["orch_layers", "project_id"], |row| row.get(0))?;
    if per_project == 0 {
        return Ok(());
    }
    let source: Option<i64> = tx
        .query_row(ORCH_SOURCE_PROJECT_SQL, [], |row| row.get(0))
        .optional()?;
    for table in ORCH_TABLES {
        tx.execute_batch(&format!("ALTER TABLE {table} RENAME TO {table}_legacy"))?;
    }
    tx.execute_batch(SCHEMA)?;
    tx.execute_batch(ORCH_RULES_SCHEMA)?;
    if let Some(project_id) = source {
        tx.execute_batch(&ORCH_COPY_SQL.replace("{project_id}", &project_id.to_string()))?;
    }
    for table in ORCH_TABLES.iter().rev() {
        tx.execute_batch(&format!("DROP TABLE {table}_legacy"))?;
    }
    Ok(())
}

// Antes de o fluxo gravar o canal em toda mensagem, a tela deduzia o canal de uma mensagem entre agentes pelos membros
// (o menor canal que tem os dois; empate, o de menor id). A dedução vira dado uma única vez, junto com a coluna item_id.
fn backfill_agent_message_channels(tx: &Transaction) -> rusqlite::Result<()> {
    let mut channels: Vec<(i64, i64, Vec<String>)> = Vec::new();
    {
        let mut statement = tx.prepare("SELECT id, project_id, members FROM channels ORDER BY id")?;
        let rows = statement.query_map([], |row| {
            Ok((row.get::<_, i64>(0)?, row.get::<_, i64>(1)?, row.get::<_, String>(2)?))
        })?;
        for row in rows {
            let (id, project_id, members) = row?;
            if let Ok(members) = serde_json::from_str::<Vec<String>>(&members) {
                channels.push((id, project_id, members));
            }
        }
    }
    if channels.is_empty() {
        return Ok(());
    }
    let mut updates: Vec<(i64, i64)> = Vec::new();
    {
        let mut statement = tx.prepare(
            "SELECT id, project_id, from_agent, to_agent FROM messages \
             WHERE channel_id IS NULL AND from_agent <> 'user' AND to_agent <> 'user'",
        )?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, i64>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, String>(3)?,
            ))
        })?;
        for row in rows {
            let (message_id, project_id, from, to) = row?;
            let best = channels
                .iter()
                .filter(|(_, channel_project, members)| {
                    *channel_project == project_id && members.contains(&from) && members.contains(&to)
                })
                .min_by_key(|(id, _, members)| (members.len(), *id));
            if let Some((channel_id, _, _)) = best {
                updates.push((message_id, *channel_id));
            }
        }
    }
    for (message_id, channel_id) in updates {
        tx.execute("UPDATE messages SET channel_id = ?1 WHERE id = ?2", [channel_id, message_id])?;
    }
    Ok(())
}

// schema.sql só roda em banco novo; cada coluna nova passa por aqui em toda abertura e entra só se faltar.
fn ensure_column(
    conn: &Connection,
    table: &str,
    column: &str,
    declaration: &str,
) -> rusqlite::Result<()> {
    let present: i64 = conn.query_row(HAS_COLUMN, [table, column], |row| row.get(0))?;
    if present == 0 {
        conn.execute_batch(&format!(
            "ALTER TABLE {table} ADD COLUMN {column} {declaration}"
        ))?;
    }
    Ok(())
}

fn table_exists(tx: &Connection, table: &str) -> rusqlite::Result<bool> {
    tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        [table],
        |row| row.get(0),
    )
}

fn with_flow_nodes(sql: &str) -> String {
    sql.replace("{start}", FLOW_START)
        .replace("{end}", FLOW_END)
}

// Roda uma vez, enquanto orch_flow_gateways ainda não existe: as regras de camada e os líderes viram arestas (e gateways)
// e os agentes ganham posição. As arestas de antes dos gateways eram só derivadas das regras, então são refeitas.
// Depois disso o fluxo é só do usuário, então reabrir o app não recria nada. orch_rules continua até a política ler as arestas.
struct ParallelSender {
    team_id: String,
    agent_id: String,
    pos_y: f64,
    when_event: String,
    action: String,
    kind: String,
    to_layer: String,
    return_limit: i64,
}

fn insert_migrated_edge(
    tx: &Transaction,
    team_id: &str,
    from_node: &str,
    to_node: &str,
    rule: (&str, &str, &str, Option<i64>),
) -> rusqlite::Result<()> {
    let (when_event, action, kind, turn_limit) = rule;
    tx.execute(
        INSERT_EDGE_SQL,
        rusqlite::params![
            team_id, from_node, to_node, "fluxo", "sincrona", when_event, false, action, kind,
            turn_limit, 0.0, ""
        ],
    )?;
    Ok(())
}

// Regra em paralelo para 2 ou mais agentes do time: o remetente liga a um gateway paralelo, a meio caminho entre ele
// e os destinos, e o gateway entrega a cada destino.
fn migrate_parallel_rules(tx: &Transaction) -> rusqlite::Result<()> {
    let senders: Vec<ParallelSender> = {
        let mut statement = tx.prepare(
            "SELECT a.team_id, a.agent_id, a.pos_y, r.when_event, r.action, r.kind, r.to_layer, r.return_limit \
             FROM orch_rules r JOIN orch_placements a ON a.layer_id = r.from_layer \
             WHERE r.exec_mode = 'paralelo' AND r.to_layer <> 'voce' ORDER BY r.position, a.agent_id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(ParallelSender {
                team_id: row.get(0)?,
                agent_id: row.get(1)?,
                pos_y: row.get(2)?,
                when_event: row.get(3)?,
                action: row.get(4)?,
                kind: row.get(5)?,
                to_layer: row.get(6)?,
                return_limit: row.get(7)?,
            })
        })?;
        rows.collect::<rusqlite::Result<_>>()?
    };
    let mut next_gateway = 1;
    for sender in senders {
        let destinations: Vec<(String, f64, f64)> = {
            let mut statement = tx.prepare(
                "SELECT agent_id, pos_x, pos_y FROM orch_placements \
                 WHERE layer_id = ?1 AND team_id = ?2 ORDER BY agent_id",
            )?;
            let rows = statement.query_map([&sender.to_layer, &sender.team_id], |row| {
                Ok((row.get(0)?, row.get(1)?, row.get(2)?))
            })?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        if destinations.len() < 2 {
            continue;
        }
        let count = destinations.len() as f64;
        let center_x = destinations.iter().map(|(_, x, _)| x).sum::<f64>() / count;
        let center_y = destinations.iter().map(|(_, _, y)| y).sum::<f64>() / count;
        let gateway = format!("gw-{next_gateway}");
        next_gateway += 1;
        tx.execute(
            "INSERT INTO orch_flow_gateways (id, team_id, kind, pos_x, pos_y) VALUES (?1, ?2, 'paralelo', ?3, ?4)",
            rusqlite::params![gateway, sender.team_id, center_x, (sender.pos_y + center_y) / 2.0],
        )?;
        let turn_limit = (sender.action == "devolver").then_some(sender.return_limit);
        insert_migrated_edge(
            tx,
            &sender.team_id,
            &sender.agent_id,
            &gateway,
            (&sender.when_event, &sender.action, &sender.kind, turn_limit),
        )?;
        for (destination, _, _) in &destinations {
            insert_migrated_edge(
                tx,
                &sender.team_id,
                &gateway,
                destination,
                ("tarefa_concluida", "delegar", &sender.kind, None),
            )?;
        }
    }
    Ok(())
}

// A tabela antiga só aceitava delegar, devolver e escalar, e não guardava a seta da passagem: ela é refeita com as
// linhas antigas copiadas (edge_id nulo). Roda só enquanto a restrição antiga existir.
fn rebuild_handoffs_with_flow(tx: &Transaction) -> rusqlite::Result<()> {
    let definition: String = tx.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'orch_handoffs'",
        [],
        |row| row.get(0),
    )?;
    if definition.contains("'consultar'") {
        return Ok(());
    }
    tx.execute_batch(
        "ALTER TABLE orch_handoffs RENAME TO orch_handoffs_legacy;
         DROP INDEX IF EXISTS orch_handoffs_by_project;",
    )?;
    tx.execute_batch(SCHEMA)?;
    tx.execute_batch(
        "INSERT INTO orch_handoffs (id, project_id, run_id, from_agent, to_agent, from_layer, to_layer,
            action, kind, item_id, return_count, message_id, created_at, event)
            SELECT id, project_id, run_id, from_agent, to_agent, from_layer, to_layer,
                action, kind, item_id, return_count, message_id, created_at, event
            FROM orch_handoffs_legacy;
         DROP TABLE orch_handoffs_legacy;",
    )
}

fn migrate_flow(tx: &Transaction) -> rusqlite::Result<()> {
    let migrated = table_exists(tx, "orch_flow_gateways")?;
    ensure_column(tx, "orch_placements", "pos_x", "REAL NOT NULL DEFAULT 0")?;
    ensure_column(tx, "orch_placements", "pos_y", "REAL NOT NULL DEFAULT 0")?;
    ensure_column(
        tx,
        "orch_placements",
        "criteria",
        "TEXT NOT NULL DEFAULT '' CHECK (length(criteria) <= 4000)",
    )?;
    ensure_column(
        tx,
        "orch_placements",
        "max_worktrees",
        "INTEGER CHECK (max_worktrees IS NULL OR max_worktrees BETWEEN 1 AND 8)",
    )?;
    ensure_column(tx, "orch_teams", "start_x", "REAL")?;
    ensure_column(tx, "orch_teams", "start_y", "REAL")?;
    ensure_column(tx, "orch_teams", "end_x", "REAL")?;
    ensure_column(tx, "orch_teams", "end_y", "REAL")?;
    ensure_column(
        tx,
        "orch_teams",
        "final_validation",
        "TEXT NOT NULL DEFAULT 'manual' CHECK (final_validation IN ('manual','automatica'))",
    )?;
    ensure_column(
        tx,
        "orch_teams",
        "judge_full_flow",
        "INTEGER NOT NULL DEFAULT 0 CHECK (judge_full_flow IN (0,1))",
    )?;
    tx.execute_batch(TASK_STAGE_SCHEMA)?;
    ensure_column(tx, "backlog_items", "closed_by", "TEXT")?;
    ensure_column(
        tx,
        "backlog_items",
        "auto_attempts",
        "INTEGER NOT NULL DEFAULT 0",
    )?;
    ensure_column(tx, "backlog_items", "cycle_started_at", "INTEGER")?;
    rebuild_handoffs_with_flow(tx)?;
    tx.execute_batch(&with_flow_nodes(FLOW_SCHEMA))?;
    ensure_column(
        tx,
        "orch_flow_edges",
        "instructions",
        "TEXT NOT NULL DEFAULT '' CHECK (length(instructions) <= 4000)",
    )?;
    if migrated {
        return Ok(());
    }
    if !table_exists(tx, "orch_rules")? {
        return Ok(());
    }
    tx.execute_batch("DELETE FROM orch_flow_edges")?;
    tx.execute_batch(FLOW_POSITIONS_SQL)?;
    tx.execute_batch(&with_flow_nodes(FLOW_FROM_RULES_SQL))?;
    migrate_parallel_rules(tx)?;
    tx.execute_batch(&with_flow_nodes(FLOW_START_FROM_LEADERS_SQL))
}

fn migrate_plan_artifacts(tx: &Transaction) -> rusqlite::Result<()> {
    let pending = {
        let mut statement = tx.prepare(PLANS_WITHOUT_ARTIFACT_SQL)?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get::<_, i64>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, String>(2)?,
                row.get::<_, Option<String>>(3)?,
                row.get::<_, String>(4)?,
            ))
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    for (project_id, item_id, text, agent, title) in pending {
        let draft = parse_proposal(&text);
        replace_artifact(tx, project_id, &item_id, &title, &text, agent.as_deref(), &draft)?;
    }
    Ok(())
}

// Índice full-text FTS5 sincronizado por triggers para a paleta de busca global (095).
const SEARCH_PROJECTS_FTS_SQL: &str = "
    CREATE VIRTUAL TABLE IF NOT EXISTS search_projects_fts USING fts5(
        name,
        description,
        path,
        origin_repo,
        tokenize = 'unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER IF NOT EXISTS search_projects_ai AFTER INSERT ON projects BEGIN
        INSERT INTO search_projects_fts(rowid, name, description, path, origin_repo)
        VALUES (NEW.id, COALESCE(NEW.name, ''), COALESCE(NEW.description, ''), COALESCE(NEW.path, ''), COALESCE(NEW.origin_repo, ''));
    END;
    CREATE TRIGGER IF NOT EXISTS search_projects_au AFTER UPDATE ON projects BEGIN
        DELETE FROM search_projects_fts WHERE rowid = OLD.id;
        INSERT INTO search_projects_fts(rowid, name, description, path, origin_repo)
        VALUES (NEW.id, COALESCE(NEW.name, ''), COALESCE(NEW.description, ''), COALESCE(NEW.path, ''), COALESCE(NEW.origin_repo, ''));
    END;
    CREATE TRIGGER IF NOT EXISTS search_projects_ad AFTER DELETE ON projects BEGIN
        DELETE FROM search_projects_fts WHERE rowid = OLD.id;
    END;
";

const SEARCH_PROJECTS_BACKFILL_SQL: &str = "
    INSERT INTO search_projects_fts(rowid, name, description, path, origin_repo)
    SELECT id, COALESCE(name, ''), COALESCE(description, ''), COALESCE(path, ''), COALESCE(origin_repo, '')
    FROM projects;
";

const SEARCH_CARDS_FTS_SQL: &str = "
    CREATE VIRTUAL TABLE IF NOT EXISTS search_cards_fts USING fts5(
        code,
        title,
        description,
        tags,
        tokenize = 'unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER IF NOT EXISTS search_cards_ai AFTER INSERT ON backlog_items BEGIN
        INSERT INTO search_cards_fts(rowid, code, title, description, tags)
        VALUES (
            NEW.rowid,
            COALESCE(NEW.id, ''),
            COALESCE(NEW.title, ''),
            COALESCE(NEW.description, ''),
            trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '\"', ' '), ',', ' '))
        );
    END;
    CREATE TRIGGER IF NOT EXISTS search_cards_au AFTER UPDATE ON backlog_items BEGIN
        DELETE FROM search_cards_fts WHERE rowid = OLD.rowid;
        INSERT INTO search_cards_fts(rowid, code, title, description, tags)
        VALUES (
            NEW.rowid,
            COALESCE(NEW.id, ''),
            COALESCE(NEW.title, ''),
            COALESCE(NEW.description, ''),
            trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '\"', ' '), ',', ' '))
        );
    END;
    CREATE TRIGGER IF NOT EXISTS search_cards_ad AFTER DELETE ON backlog_items BEGIN
        DELETE FROM search_cards_fts WHERE rowid = OLD.rowid;
    END;
";

const SEARCH_CARDS_BACKFILL_SQL: &str = "
    INSERT INTO search_cards_fts(rowid, code, title, description, tags)
    SELECT
        rowid,
        COALESCE(id, ''),
        COALESCE(title, ''),
        COALESCE(description, ''),
        trim(replace(replace(replace(replace(COALESCE(tags, ''), '[', ' '), ']', ' '), '\"', ' '), ',', ' '))
    FROM backlog_items;
";

const SEARCH_MESSAGES_FTS_SQL: &str = "
    CREATE VIRTUAL TABLE IF NOT EXISTS search_messages_fts USING fts5(
        text,
        from_agent,
        to_agent,
        item_id,
        tokenize = 'unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER IF NOT EXISTS search_messages_ai AFTER INSERT ON messages BEGIN
        INSERT INTO search_messages_fts(rowid, text, from_agent, to_agent, item_id)
        VALUES (
            NEW.id,
            CASE
                WHEN trim(COALESCE(NEW.text, '')) <> '' THEN NEW.text
                WHEN NEW.task_result IS NOT NULL AND json_valid(NEW.task_result) THEN COALESCE(json_extract(NEW.task_result, '$.objective'), '')
                ELSE ''
            END,
            COALESCE(NEW.from_agent, ''),
            COALESCE(NEW.to_agent, ''),
            ''
        );
    END;
    CREATE TRIGGER IF NOT EXISTS search_messages_au AFTER UPDATE OF text, from_agent, to_agent, task_result ON messages BEGIN
        UPDATE search_messages_fts
        SET text = CASE
                WHEN trim(COALESCE(NEW.text, '')) <> '' THEN NEW.text
                WHEN NEW.task_result IS NOT NULL AND json_valid(NEW.task_result) THEN COALESCE(json_extract(NEW.task_result, '$.objective'), '')
                ELSE ''
            END,
            from_agent = COALESCE(NEW.from_agent, ''),
            to_agent = COALESCE(NEW.to_agent, '')
        WHERE rowid = NEW.id;
    END;
    CREATE TRIGGER IF NOT EXISTS search_messages_ad AFTER DELETE ON messages BEGIN
        DELETE FROM search_messages_fts WHERE rowid = OLD.id;
    END;
";

const SEARCH_MESSAGES_BACKFILL_SQL: &str = "
    INSERT INTO search_messages_fts(rowid, text, from_agent, to_agent, item_id)
    SELECT
        id,
        CASE
            WHEN trim(COALESCE(text, '')) <> '' THEN text
            WHEN task_result IS NOT NULL AND json_valid(task_result) THEN COALESCE(json_extract(task_result, '$.objective'), '')
            ELSE ''
        END,
        COALESCE(from_agent, ''),
        COALESCE(to_agent, ''),
        COALESCE(item_id, '')
    FROM messages;
";

const SEARCH_PLANS_FTS_SQL: &str = "
    CREATE VIRTUAL TABLE IF NOT EXISTS search_plans_fts USING fts5(
        title,
        summary,
        detail,
        tags,
        tokenize = 'unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER IF NOT EXISTS search_plans_ai AFTER INSERT ON artifacts BEGIN
        INSERT INTO search_plans_fts(rowid, title, summary, detail, tags)
        VALUES (
            NEW.rowid,
            COALESCE(NEW.title, ''),
            COALESCE(NEW.summary, ''),
            COALESCE(NEW.detail, ''),
            trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '\"', ' '), ',', ' '))
        );
    END;
    CREATE TRIGGER IF NOT EXISTS search_plans_au AFTER UPDATE ON artifacts BEGIN
        DELETE FROM search_plans_fts WHERE rowid = OLD.rowid;
        INSERT INTO search_plans_fts(rowid, title, summary, detail, tags)
        VALUES (
            NEW.rowid,
            COALESCE(NEW.title, ''),
            COALESCE(NEW.summary, ''),
            COALESCE(NEW.detail, ''),
            trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '\"', ' '), ',', ' '))
        );
    END;
    CREATE TRIGGER IF NOT EXISTS search_plans_ad AFTER DELETE ON artifacts BEGIN
        DELETE FROM search_plans_fts WHERE rowid = OLD.rowid;
    END;
";

const SEARCH_PLANS_BACKFILL_SQL: &str = "
    INSERT INTO search_plans_fts(rowid, title, summary, detail, tags)
    SELECT
        rowid,
        COALESCE(title, ''),
        COALESCE(summary, ''),
        COALESCE(detail, ''),
        trim(replace(replace(replace(replace(COALESCE(tags, ''), '[', ' '), ']', ' '), '\"', ' '), ',', ' '))
    FROM artifacts;
";

const SEARCH_ARTIFACTS_FTS_SQL: &str = "
    CREATE VIRTUAL TABLE IF NOT EXISTS search_artifacts_fts USING fts5(
        title,
        summary,
        body,
        tags,
        tokenize = 'unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER IF NOT EXISTS search_artifacts_ai AFTER INSERT ON artifact_documents BEGIN
        INSERT INTO search_artifacts_fts(rowid, title, summary, body, tags)
        VALUES (
            NEW.rowid,
            COALESCE(NEW.title, ''),
            COALESCE(NEW.summary, ''),
            COALESCE(NEW.body, ''),
            trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '\"', ' '), ',', ' '))
        );
    END;
    CREATE TRIGGER IF NOT EXISTS search_artifacts_au AFTER UPDATE ON artifact_documents BEGIN
        DELETE FROM search_artifacts_fts WHERE rowid = OLD.rowid;
        INSERT INTO search_artifacts_fts(rowid, title, summary, body, tags)
        VALUES (
            NEW.rowid,
            COALESCE(NEW.title, ''),
            COALESCE(NEW.summary, ''),
            COALESCE(NEW.body, ''),
            trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '\"', ' '), ',', ' '))
        );
    END;
    CREATE TRIGGER IF NOT EXISTS search_artifacts_ad AFTER DELETE ON artifact_documents BEGIN
        DELETE FROM search_artifacts_fts WHERE rowid = OLD.rowid;
    END;
";

const SEARCH_ARTIFACTS_BACKFILL_SQL: &str = "
    INSERT INTO search_artifacts_fts(rowid, title, summary, body, tags)
    SELECT
        rowid,
        COALESCE(title, ''),
        COALESCE(summary, ''),
        COALESCE(body, ''),
        trim(replace(replace(replace(replace(COALESCE(tags, ''), '[', ' '), ']', ' '), '\"', ' '), ',', ' '))
    FROM artifact_documents;
";

const SEARCH_MEMORIES_FTS_SQL: &str = "
    CREATE VIRTUAL TABLE IF NOT EXISTS search_memories_fts USING fts5(
        fact,
        source,
        tokenize='unicode61 remove_diacritics 2'
    );
    CREATE TRIGGER IF NOT EXISTS search_memories_ai AFTER INSERT ON project_memories BEGIN
        INSERT INTO search_memories_fts(rowid, fact, source)
        VALUES (NEW.rowid, COALESCE(NEW.fact, ''), COALESCE(NEW.source, ''));
    END;
    CREATE TRIGGER IF NOT EXISTS search_memories_au AFTER UPDATE ON project_memories BEGIN
        DELETE FROM search_memories_fts WHERE rowid = OLD.rowid;
        INSERT INTO search_memories_fts(rowid, fact, source)
        VALUES (NEW.rowid, COALESCE(NEW.fact, ''), COALESCE(NEW.source, ''));
    END;
    CREATE TRIGGER IF NOT EXISTS search_memories_ad AFTER DELETE ON project_memories BEGIN
        DELETE FROM search_memories_fts WHERE rowid = OLD.rowid;
    END;
";

const SEARCH_MEMORIES_BACKFILL_SQL: &str = "
    INSERT INTO search_memories_fts(rowid, fact, source)
    SELECT rowid, COALESCE(fact, ''), COALESCE(source, '')
    FROM project_memories;
";

fn ensure_fts_index(
    tx: &Transaction,
    table_name: &str,
    schema_and_triggers: &str,
    backfill_sql: &str,
) -> rusqlite::Result<()> {
    let existed = table_exists(tx, table_name)?;
    tx.execute_batch(schema_and_triggers)?;
    if !existed {
        tx.execute_batch(backfill_sql)?;
    }
    Ok(())
}

fn migrate_search_fts(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_fts_index(
        tx,
        "search_projects_fts",
        SEARCH_PROJECTS_FTS_SQL,
        SEARCH_PROJECTS_BACKFILL_SQL,
    )?;
    ensure_fts_index(
        tx,
        "search_cards_fts",
        SEARCH_CARDS_FTS_SQL,
        SEARCH_CARDS_BACKFILL_SQL,
    )?;
    ensure_fts_index(
        tx,
        "search_messages_fts",
        SEARCH_MESSAGES_FTS_SQL,
        SEARCH_MESSAGES_BACKFILL_SQL,
    )?;
    ensure_fts_index(
        tx,
        "search_plans_fts",
        SEARCH_PLANS_FTS_SQL,
        SEARCH_PLANS_BACKFILL_SQL,
    )?;
    ensure_fts_index(
        tx,
        "search_artifacts_fts",
        SEARCH_ARTIFACTS_FTS_SQL,
        SEARCH_ARTIFACTS_BACKFILL_SQL,
    )?;
    ensure_fts_index(
        tx,
        "search_memories_fts",
        SEARCH_MEMORIES_FTS_SQL,
        SEARCH_MEMORIES_BACKFILL_SQL,
    )?;
    Ok(())
}

// Micro-tarefa vira card filho do item (D10); id derivado e lista esvaziada tornam a migração repetível.
fn migrate_micro_tasks(tx: &Transaction) -> rusqlite::Result<()> {
    let parents = {
        let mut statement = tx.prepare(&MICRO_TASK_PARENTS_SQL.replace("{tasks}", VALID_TASKS))?;
        let rows = statement.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?;
        rows.collect::<rusqlite::Result<Vec<_>>>()?
    };
    tx.execute_batch(&MICRO_TASK_CARDS_SQL.replace("{tasks}", VALID_TASKS))?;
    tx.execute_batch(&CLEAR_MICRO_TASKS_SQL.replace("{tasks}", VALID_TASKS))?;
    for (project_id, item_id) in parents {
        refresh_children(tx, project_id, &item_id)?;
    }
    Ok(())
}

fn migrate_artifact_documents(tx: &Transaction) -> rusqlite::Result<()> {
    let sql: String = tx.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'artifact_documents'",
        [],
        |row| row.get(0),
    )?;
    if !sql.contains("'arquivo'") {
        tx.execute_batch("ALTER TABLE artifact_documents RENAME TO artifact_documents_legacy;")?;
        tx.execute_batch(ARTIFACT_DOCUMENTS_SCHEMA)?;
        tx.execute_batch(
            "INSERT INTO artifact_documents
             (project_id, id, kind, seq, title, summary, body, tags, author, created_at, updated_at)
             SELECT project_id, id, kind, seq, title, summary, body, tags, author, created_at, updated_at
             FROM artifact_documents_legacy;
             DROP TABLE artifact_documents_legacy;
             DROP TABLE IF EXISTS search_artifacts_fts;",
        )?;
    }
    ensure_column(tx, "artifact_documents", "file_path", "TEXT")
}

// Preenche closed_at apenas para cards já em Done sem data; mantém NULL se não houver histórico.
fn backfill_done_closed_at(tx: &Transaction) -> rusqlite::Result<()> {
    let mut stmt = tx.prepare(
        "SELECT project_id, id, activity, cycle_started_at FROM backlog_items \
         WHERE \"column\" = 'Done' AND closed_at IS NULL",
    )?;
    let rows: Vec<(i64, String, String, Option<i64>)> = stmt
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    drop(stmt);

    for (project_id, id, activity_raw, cycle_started_at) in rows {
        let activity_ts = serde_json::from_str::<Vec<Activity>>(&activity_raw)
            .ok()
            .and_then(|entries| {
                entries
                    .iter()
                    .filter_map(|entry| parse_activity_timestamp_ms(&entry.at))
                    .max()
            });
        if let Some(closed_at) = activity_ts.or(cycle_started_at) {
            tx.execute(
                "UPDATE backlog_items SET closed_at = ?3 \
                 WHERE project_id = ?1 AND id = ?2 AND closed_at IS NULL",
                rusqlite::params![project_id, id, closed_at],
            )?;
        }
    }
    Ok(())
}

// Recovery de startup: execuções que estavam em andamento quando o app fechou passam a 'interrompido'.
// Roda a cada abertura do banco, independente de `schema_version`.
pub(super) fn recover_interrupted_runs(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE orch_runs SET state = 'interrompido' WHERE state = 'em_andamento'",
        [],
    )?;
    Ok(())
}

type MigrationFn = fn(&Transaction) -> rusqlite::Result<()>;

const MIGRATIONS: &[(i64, MigrationFn)] = &[
    (20, migrate_v20_consolidate_post_baseline),
    (21, migrate_v21_message_pagination_indexes),
    (22, migrate_v22_orch_events),
    (23, migrate_v23_pty_workspace),
    (24, migrate_v24_backlog_execution_style),
    (25, migrate_v25_artifact_groups),
    (26, migrate_v26_backlog_workspace_mode),
    (27, migrate_v27_channel_instructions),
    (28, migrate_v28_channel_team_and_archive),
    (29, migrate_v29_artifact_archived_at),
    (30, migrate_v30_decision_questions),
    (31, migrate_v31_project_worktree_and_gate),
    (32, migrate_v32_criterion_blocked),
    (33, migrate_v33_quick_runs_and_card_budget),
];

pub(super) fn migrate(conn: &mut Connection) -> rusqlite::Result<()> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS schema_version (version INTEGER NOT NULL)")?;
    let mut current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
        [],
        |row| row.get(0),
    )?;
    if current == 0 {
        let tx = conn.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.execute(
            "INSERT INTO schema_version(version) VALUES (?1)",
            [BASELINE_VERSION],
        )?;
        tx.commit()?;
        current = BASELINE_VERSION;
    } else if current < BASELINE_VERSION {
        return Err(rusqlite::Error::InvalidParameterName(format!(
            "banco na versão {current}; a versão mínima suportada é {BASELINE_VERSION}"
        )));
    }
    for &(version, step) in MIGRATIONS {
        if current < version {
            let tx = conn.transaction()?;
            step(&tx)?;
            tx.execute("INSERT INTO schema_version(version) VALUES (?1)", [version])?;
            tx.commit()?;
            current = version;
        }
    }
    Ok(())
}

fn migrate_v20_consolidate_post_baseline(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(RUNS_SCHEMA)?;
    tx.execute_batch(PERMISSION_SCHEMA)?;
    tx.execute_batch(ARTIFACTS_SCHEMA)?;
    tx.execute_batch(ARTIFACT_DOCUMENTS_SCHEMA)?;
    tx.execute_batch(ATTACHMENTS_SCHEMA)?;
    tx.execute_batch(QUEUED_REQUESTS_SCHEMA)?;
    tx.execute_batch(USAGE_RECORDS_SCHEMA)?;
    tx.execute_batch(TURN_WORK_STEPS_SCHEMA)?;
    tx.execute_batch(LEARNING_SCHEMA)?;
    tx.execute_batch(SPRINTS_SCHEMA)?;
    tx.execute_batch(TASK_EXECUTIONS_SCHEMA)?;
    tx.execute_batch(DECISIONS_SCHEMA)?;
    ensure_column(tx, "backlog_items", "review_gate", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(tx, "backlog_items", "sprint_id", "TEXT")?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS backlog_items_by_sprint ON backlog_items(project_id, sprint_id)",
    )?;
    ensure_column(tx, "project_memories", "valid_from", "INTEGER")?;
    ensure_column(tx, "project_memories", "valid_until", "INTEGER")?;
    ensure_column(tx, "project_memories", "superseded_by", "TEXT")?;
    ensure_column(tx, "project_memories", "wing", "TEXT")?;
    ensure_column(tx, "project_memories", "room", "TEXT")?;
    ensure_column(tx, "memory_edges", "valid_until", "INTEGER")?;
    ensure_column(tx, "memory_edges", "confidence", "REAL NOT NULL DEFAULT 0.5")?;
    ensure_column(tx, "backlog_items", "archived_at", "TEXT")?;
    ensure_column(tx, "orch_handoffs", "event", "TEXT")?;
    ensure_column(tx, "backlog_items", "branch", "TEXT")?;
    ensure_column(tx, "backlog_items", "worktree_path", "TEXT")?;
    ensure_column(tx, "backlog_items", "plan_note", "TEXT")?;
    ensure_column(tx, "backlog_items", "public_id", "TEXT")?;
    ensure_column(tx, "backlog_items", "effort", "INTEGER")?;
    ensure_column(tx, "backlog_items", "user_request", "TEXT")?;
    ensure_column(tx, "queued_requests", "user_authored", "INTEGER NOT NULL DEFAULT 0")?;
    let had_message_item_id: i64 =
        tx.query_row(HAS_COLUMN, ["messages", "item_id"], |row| row.get(0))?;
    ensure_column(tx, "messages", "item_id", "TEXT")?;
    tx.execute_batch("CREATE INDEX IF NOT EXISTS messages_by_item ON messages(project_id, item_id)")?;
    if had_message_item_id == 0 {
        backfill_agent_message_channels(tx)?;
    }
    ensure_column(tx, "projects", "setup_command", "TEXT")?;
    ensure_column(tx, "projects", "teardown_command", "TEXT")?;
    ensure_column(tx, "projects", "worktree_copy_paths", "TEXT")?;
    ensure_column(tx, "projects", "worktree_cache_node", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(tx, "projects", "worktree_cache_rust", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(tx, "projects", "verification_commands", "TEXT")?;
    ensure_column(tx, "projects", "verification_max_attempts", "INTEGER NOT NULL DEFAULT 3")?;
    ensure_column(tx, "orch_teams", "leader_agent", "TEXT")?;
    ensure_column(tx, "messages", "usage", "TEXT")?;
    ensure_column(tx, "messages", "task_result", "TEXT")?;
    ensure_column(tx, "permission_rules", "last_used_at", "INTEGER")?;
    ensure_column(tx, "backlog_items", "closed_at", "INTEGER")?;
    make_orchestration_global(tx)?;
    migrate_flow(tx)?;
    backfill_done_closed_at(tx)?;
    tx.execute_batch("DROP TABLE IF EXISTS orch_rules")?;
    tx.execute_batch(&legacy_agent_sql())?;
    migrate_plan_artifacts(tx)?;
    migrate_micro_tasks(tx)?;
    migrate_artifact_documents(tx)?;
    ensure_column(tx, "artifact_documents", "item_id", "TEXT")?;
    ensure_column(tx, "artifact_documents", "execution_id", "INTEGER")?;
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS artifact_documents_by_item ON artifact_documents(project_id, item_id)",
    )?;
    migrate_search_fts(tx)?;
    Ok(())
}

fn migrate_v21_message_pagination_indexes(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS messages_by_project_channel ON messages (project_id, channel_id, id);
         CREATE INDEX IF NOT EXISTS messages_by_project_item ON messages (project_id, item_id, id);",
    )
}

fn migrate_v22_orch_events(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS orch_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            item_id TEXT,
            agent TEXT,
            kind TEXT NOT NULL,
            payload TEXT NOT NULL DEFAULT '{}',
            created_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS orch_events_by_project ON orch_events (project_id, id DESC);
        CREATE INDEX IF NOT EXISTS orch_events_by_item ON orch_events (project_id, item_id, id DESC);",
    )
}

fn migrate_v23_pty_workspace(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS pty_workspace_sessions (
            id TEXT PRIMARY KEY,
            position INTEGER NOT NULL,
            provider_id TEXT NOT NULL,
            model TEXT NOT NULL DEFAULT '',
            effort TEXT,
            cwd TEXT NOT NULL DEFAULT '',
            title TEXT NOT NULL DEFAULT '',
            live_title TEXT,
            cli_session_id TEXT,
            cols INTEGER NOT NULL DEFAULT 120,
            rows INTEGER NOT NULL DEFAULT 32,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS pty_workspace_sessions_order
            ON pty_workspace_sessions (position, created_at);
        CREATE TABLE IF NOT EXISTS pty_workspace_state (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            workspace_open INTEGER NOT NULL DEFAULT 0 CHECK (workspace_open IN (0,1)),
            dock_mode INTEGER NOT NULL DEFAULT 0 CHECK (dock_mode IN (0,1)),
            dock_fraction REAL NOT NULL DEFAULT 0.52,
            layout_mode TEXT NOT NULL DEFAULT 'auto' CHECK (layout_mode IN ('auto','columns')),
            focused_id TEXT,
            zoomed_id TEXT
        );",
    )
}

fn migrate_v24_backlog_execution_style(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "backlog_items", "execution_style", "TEXT")
}

fn migrate_v26_backlog_workspace_mode(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "backlog_items", "workspace_mode", "TEXT")
}

fn migrate_v27_channel_instructions(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "channels", "instructions", "TEXT NOT NULL DEFAULT ''")
}

fn migrate_v28_channel_team_and_archive(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "channels", "team_id", "TEXT")?;
    ensure_column(tx, "channels", "archived_at", "INTEGER")?;
    tx.execute_batch(
        "CREATE UNIQUE INDEX IF NOT EXISTS channels_project_team_unique
            ON channels(project_id, team_id)
            WHERE team_id IS NOT NULL;",
    )
}

fn migrate_v29_artifact_archived_at(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "artifact_documents", "archived_at", "INTEGER")?;
    ensure_column(tx, "artifacts", "archived_at", "INTEGER")?;
    ensure_column(tx, "memory_edges", "confidence", "REAL NOT NULL DEFAULT 0.5")
}

fn migrate_v30_decision_questions(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "decisions", "questions", "TEXT NOT NULL DEFAULT '[]'")
}

fn migrate_v31_project_worktree_and_gate(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "projects", "worktree_copy_paths", "TEXT")?;
    ensure_column(tx, "projects", "worktree_cache_node", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(tx, "projects", "worktree_cache_rust", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(tx, "projects", "verification_commands", "TEXT")?;
    ensure_column(tx, "projects", "verification_max_attempts", "INTEGER NOT NULL DEFAULT 3")
}

fn migrate_v32_criterion_blocked(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_column(tx, "artifact_criteria", "blocked", "INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(tx, "artifact_criteria", "blocked_reason", "TEXT")
}

fn migrate_v33_quick_runs_and_card_budget(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS quick_runs (
            id TEXT PRIMARY KEY,
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            prompt TEXT NOT NULL,
            agent TEXT NOT NULL,
            provider_id TEXT,
            model TEXT,
            worktree_path TEXT,
            branch TEXT,
            base_ref TEXT,
            status TEXT NOT NULL DEFAULT 'running',
            promoted_card_id TEXT,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL
        );
        CREATE INDEX IF NOT EXISTS idx_quick_runs_project
            ON quick_runs(project_id, updated_at DESC);",
    )?;
    ensure_column(tx, "backlog_items", "budget_usd", "REAL")?;
    ensure_column(tx, "backlog_items", "preferred_provider", "TEXT")?;
    ensure_column(tx, "backlog_items", "preferred_model", "TEXT")?;
    ensure_column(tx, "projects", "default_card_budget_usd", "REAL")
}

fn migrate_v25_artifact_groups(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS artifact_groups (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL,
            seq INTEGER NOT NULL,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '',
            color TEXT,
            sort_order INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            PRIMARY KEY (project_id, id)
        );
        CREATE INDEX IF NOT EXISTS idx_artifact_groups_project
            ON artifact_groups(project_id, sort_order, updated_at DESC);",
    )?;
    ensure_column(tx, "artifact_documents", "group_id", "TEXT")
}
