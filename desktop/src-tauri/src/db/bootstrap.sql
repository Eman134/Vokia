CREATE TABLE schema_version (version INTEGER NOT NULL);

CREATE TABLE projects (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        name TEXT NOT NULL,
        path TEXT NOT NULL UNIQUE,
        selected INTEGER NOT NULL DEFAULT 0,
        created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    , symbol TEXT NOT NULL DEFAULT '', description TEXT NOT NULL DEFAULT '', origin_kind TEXT NOT NULL DEFAULT 'folder', origin_repo TEXT, pinned INTEGER NOT NULL DEFAULT 0, permission_level TEXT NOT NULL DEFAULT 'liberado' CHECK (permission_level IN ('liberado','edicao','leitura')), color TEXT, setup_command TEXT, teardown_command TEXT, worktree_copy_paths TEXT, worktree_cache_node INTEGER NOT NULL DEFAULT 0, worktree_cache_rust INTEGER NOT NULL DEFAULT 0, verification_commands TEXT, verification_max_attempts INTEGER NOT NULL DEFAULT 3, default_card_budget_usd REAL);

CREATE TABLE messages (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id),
        from_agent TEXT NOT NULL,
        to_agent TEXT NOT NULL,
        text TEXT NOT NULL,
        created_at INTEGER NOT NULL
    , channel_id INTEGER, activity TEXT, request_proposal TEXT, usage TEXT, task_result TEXT, item_id TEXT);

CREATE TABLE settings (
        key TEXT PRIMARY KEY,
        value TEXT NOT NULL
    );

CREATE TABLE agent_pauses (
        project_id INTEGER NOT NULL REFERENCES projects(id),
        agent TEXT NOT NULL,
        paused_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
        PRIMARY KEY (project_id, agent)
    );

CREATE TABLE permission_approvals (
        project_id INTEGER NOT NULL REFERENCES projects(id),
        tool TEXT NOT NULL,
        command TEXT NOT NULL,
        approved_count INTEGER NOT NULL DEFAULT 0,
        last_approved_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, tool, command)
    );

CREATE TABLE agent_sessions (
        project_id INTEGER NOT NULL REFERENCES projects(id),
        agent TEXT NOT NULL,
        session_id TEXT NOT NULL,
        updated_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, agent)
    );

CREATE TABLE backlog_items (
        project_id INTEGER NOT NULL REFERENCES projects(id),
        id TEXT NOT NULL,
        title TEXT NOT NULL,
        "type" TEXT NOT NULL,
        state TEXT NOT NULL,
        stage TEXT,
        triage_step INTEGER,
        parent TEXT,
        feature TEXT,
        description TEXT,
        plan TEXT,
        who TEXT NOT NULL,
        "by" TEXT NOT NULL,
        is_new INTEGER,
        "column" TEXT NOT NULL DEFAULT 'Backlog',
        priority TEXT,
        estimate TEXT,
        effort INTEGER,
        tags TEXT NOT NULL DEFAULT '[]',
        tasks TEXT NOT NULL DEFAULT '[]',
        criteria TEXT NOT NULL DEFAULT '[]',
        questions TEXT NOT NULL DEFAULT '[]',
        links TEXT NOT NULL DEFAULT '[]',
        activity TEXT NOT NULL DEFAULT '[]',
        children_total INTEGER,
        children_done INTEGER,
        position INTEGER NOT NULL, origin TEXT NOT NULL DEFAULT 'usuario',
        sprint_id TEXT,
        closed_at INTEGER, review_gate INTEGER NOT NULL DEFAULT 0, archived_at TEXT, branch TEXT, worktree_path TEXT, plan_note TEXT, public_id TEXT, user_request TEXT, closed_by TEXT, auto_attempts INTEGER NOT NULL DEFAULT 0, cycle_started_at INTEGER, execution_style TEXT, workspace_mode TEXT, budget_usd REAL, preferred_provider TEXT, preferred_model TEXT,
        PRIMARY KEY (project_id, id)
    );

CREATE TABLE sprints (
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

CREATE TABLE item_plans (
        project_id INTEGER NOT NULL,
        item_id TEXT NOT NULL,
        state TEXT NOT NULL,
        text TEXT,
        plan_id TEXT,
        plan_name TEXT,
        plan_meta TEXT,
        agent TEXT,
        linked_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, item_id),
        FOREIGN KEY (project_id, item_id) REFERENCES backlog_items(project_id, id) ON DELETE CASCADE
    );

CREATE TABLE channels (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id),
        name TEXT NOT NULL,
        members TEXT NOT NULL,
        instructions TEXT NOT NULL DEFAULT '',
        team_id TEXT,
        archived_at INTEGER,
        created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
        UNIQUE (project_id, name)
    );

CREATE TABLE orch_handoffs (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        run_id INTEGER,
        from_agent TEXT NOT NULL,
        to_agent TEXT NOT NULL,
        from_layer TEXT,
        to_layer TEXT,
        action TEXT NOT NULL CHECK (action IN ('delegar','devolver','escalar','consultar')),
        kind TEXT NOT NULL CHECK (kind IN ('planejar','implementar','testar','revisar','pesquisar')),
        item_id TEXT,
        return_count INTEGER NOT NULL CHECK (return_count >= 0),
        message_id INTEGER,
        created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
        event TEXT,
        edge_id INTEGER
    );

CREATE TABLE orch_runs (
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

CREATE TABLE permission_denials (
        project_id INTEGER NOT NULL REFERENCES projects(id),
        tool TEXT NOT NULL,
        command TEXT NOT NULL,
        denied_count INTEGER NOT NULL DEFAULT 0,
        last_denied_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, tool, command)
    );

CREATE TABLE permission_rules (
        project_id INTEGER NOT NULL REFERENCES projects(id),
        tool TEXT NOT NULL,
        command TEXT NOT NULL,
        created_at INTEGER NOT NULL, last_used_at INTEGER,
        PRIMARY KEY (project_id, tool, command)
    );

CREATE TABLE permission_results (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id),
        agent TEXT NOT NULL,
        detail TEXT NOT NULL,
        outcome TEXT NOT NULL,
        created_at INTEGER NOT NULL
    , channel_id INTEGER, item_id TEXT);

CREATE TABLE artifacts (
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
        updated_at INTEGER NOT NULL, archived_at INTEGER,
        PRIMARY KEY (project_id, id),
        FOREIGN KEY (project_id, item_id) REFERENCES backlog_items(project_id, id) ON DELETE CASCADE
    );

CREATE TABLE artifact_criteria (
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

CREATE TABLE artifact_documents (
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
        updated_at INTEGER NOT NULL, item_id TEXT, execution_id INTEGER, group_id TEXT, archived_at INTEGER, tabs TEXT NOT NULL DEFAULT '[]', source_url TEXT, extraction_error TEXT,
        PRIMARY KEY (project_id, id),
        UNIQUE (project_id, kind, seq),
        FOREIGN KEY (project_id) REFERENCES projects(id) ON DELETE CASCADE
    );

CREATE TABLE attachments (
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

CREATE TABLE queued_requests (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        to_agent TEXT NOT NULL,
        text TEXT NOT NULL,
        channel_id INTEGER,
        item_id TEXT,
        attachments TEXT NOT NULL DEFAULT '[]',
        position INTEGER NOT NULL,
        created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    , user_authored INTEGER NOT NULL DEFAULT 0);

CREATE TABLE flow_queue (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        agent TEXT NOT NULL,
        text TEXT NOT NULL,
        context_json TEXT NOT NULL,
        created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
    );

CREATE TABLE usage_records (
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

CREATE TABLE turn_work_steps (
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

CREATE TABLE project_memories (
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
        updated_at INTEGER NOT NULL, category TEXT,
        PRIMARY KEY (project_id, id)
    );

CREATE TABLE memory_edges (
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

CREATE TABLE orchestration_events (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        event_type TEXT NOT NULL,
        agent TEXT,
        item_id TEXT,
        payload_json TEXT NOT NULL DEFAULT '{}',
        created_at INTEGER NOT NULL
    );

CREATE TABLE learning_suggestions (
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
    , category TEXT);

CREATE TABLE learning_review_state (
        project_id INTEGER PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
        last_reviewed_message_id INTEGER NOT NULL DEFAULT 0,
        turns_since_review INTEGER NOT NULL DEFAULT 0,
        last_turn_at INTEGER NOT NULL DEFAULT 0,
        last_review_at INTEGER NOT NULL DEFAULT 0
    );

CREATE TABLE task_executions (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        item_id TEXT NOT NULL,
        started_at INTEGER NOT NULL,
        ended_at INTEGER,
        outcome TEXT CHECK (outcome IS NULL OR outcome IN ('concluida','parada','falhou')),
        pause_requested INTEGER NOT NULL DEFAULT 0,
        error TEXT
    );

CREATE TABLE decisions (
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
    , questions TEXT NOT NULL DEFAULT '[]');

CREATE TABLE orch_task_stages (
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

CREATE VIRTUAL TABLE search_projects_fts USING fts5(
        name,
        description,
        path,
        origin_repo,
        tokenize = 'unicode61 remove_diacritics 2'
    );

CREATE VIRTUAL TABLE search_cards_fts USING fts5(
        code,
        title,
        description,
        tags,
        tokenize = 'unicode61 remove_diacritics 2'
    );

CREATE VIRTUAL TABLE search_messages_fts USING fts5(
        text,
        from_agent,
        to_agent,
        item_id,
        tokenize = 'unicode61 remove_diacritics 2'
    );

CREATE VIRTUAL TABLE search_plans_fts USING fts5(
        title,
        summary,
        detail,
        tags,
        tokenize = 'unicode61 remove_diacritics 2'
    );

CREATE VIRTUAL TABLE search_artifacts_fts USING fts5(
        title,
        summary,
        body,
        tags,
        tokenize = 'unicode61 remove_diacritics 2'
    );

CREATE VIRTUAL TABLE search_memories_fts USING fts5(
        fact,
        source,
        tokenize='unicode61 remove_diacritics 2'
    );

CREATE TABLE orch_events (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            item_id TEXT,
            agent TEXT,
            kind TEXT NOT NULL,
            payload TEXT NOT NULL DEFAULT '{}',
            created_at INTEGER NOT NULL
        );

CREATE TABLE pty_workspace_sessions (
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

CREATE TABLE pty_workspace_state (
            id INTEGER PRIMARY KEY CHECK (id = 1),
            workspace_open INTEGER NOT NULL DEFAULT 0 CHECK (workspace_open IN (0,1)),
            dock_mode INTEGER NOT NULL DEFAULT 0 CHECK (dock_mode IN (0,1)),
            dock_fraction REAL NOT NULL DEFAULT 0.52,
            layout_mode TEXT NOT NULL DEFAULT 'auto' CHECK (layout_mode IN ('auto','columns')),
            focused_id TEXT,
            zoomed_id TEXT
        );

CREATE TABLE artifact_groups (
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

CREATE TABLE quick_runs (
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

CREATE TABLE artifact_versions (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            artifact_id TEXT NOT NULL,
            label TEXT NOT NULL DEFAULT '',
            title TEXT NOT NULL,
            summary TEXT NOT NULL DEFAULT '',
            body TEXT NOT NULL DEFAULT '',
            tabs TEXT NOT NULL DEFAULT '[]',
            author TEXT,
            created_at INTEGER NOT NULL
        , turn_prompt TEXT, turn_response TEXT);

CREATE TABLE inbox_acks (
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        kind TEXT NOT NULL CHECK (kind IN ('review', 'error')),
        reference TEXT NOT NULL,
        detail TEXT NOT NULL DEFAULT '',
        acked_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, kind, reference, detail)
    );

CREATE TABLE project_card_settings (
        project_id INTEGER PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
        default_workspace_mode TEXT CHECK (default_workspace_mode IN ('worktree', 'local')),
        default_base_ref TEXT,
        close_issues_on_done INTEGER NOT NULL DEFAULT 0,
        linear_team_key TEXT
    );

CREATE TABLE agent_card_sessions (
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        agent TEXT NOT NULL,
        item_id TEXT NOT NULL,
        session_id TEXT NOT NULL,
        updated_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, agent, item_id)
    );

CREATE TABLE context_usage (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            node_id TEXT NOT NULL,
            sent_count INTEGER NOT NULL DEFAULT 0,
            first_sent_at INTEGER NOT NULL,
            last_sent_at INTEGER NOT NULL,
            PRIMARY KEY (project_id, node_id)
        );

CREATE TABLE memory_evidence (
        project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
        memory_id TEXT NOT NULL,
        path TEXT NOT NULL,
        content_hash TEXT NOT NULL,
        recorded_at INTEGER NOT NULL,
        PRIMARY KEY (project_id, memory_id, path)
    );

CREATE TABLE project_roles (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL,
            name TEXT NOT NULL,
            description TEXT NOT NULL DEFAULT '' CHECK (length(description) <= 500),
            instructions TEXT NOT NULL DEFAULT '' CHECK (length(instructions) <= 4000),
            created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            PRIMARY KEY (project_id, id)
        );

CREATE TABLE project_agents (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL,
            name TEXT NOT NULL,
            role TEXT NOT NULL,
            role_id TEXT,
            avatar TEXT NOT NULL,
            cli TEXT NOT NULL,
            model TEXT NOT NULL,
            model_tier TEXT,
            reasoning_effort TEXT,
            follow_default_llm INTEGER NOT NULL DEFAULT 1,
            fallback TEXT NOT NULL DEFAULT '[]',
            command TEXT NOT NULL DEFAULT '',
            builtin INTEGER NOT NULL DEFAULT 0,
            extra_instructions TEXT NOT NULL DEFAULT '',
            title TEXT,
            description TEXT,
            chat_color TEXT,
            extra_dirs TEXT NOT NULL DEFAULT '[]',
            notification_mode TEXT NOT NULL DEFAULT 'default',
            backup_mode TEXT NOT NULL DEFAULT 'global',
            created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            PRIMARY KEY (project_id, id)
        );

CREATE TABLE orch_settings (
            project_id INTEGER PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE,
            enforcement TEXT NOT NULL CHECK (enforcement IN ('off','on')),
            leader_agent TEXT NOT NULL,
            step_mode TEXT NOT NULL CHECK (step_mode IN ('lotes','livre')),
            human_gate TEXT NOT NULL CHECK (human_gate IN ('lote','fim','nunca')),
            max_parallel INTEGER NOT NULL CHECK (max_parallel BETWEEN 1 AND 8),
            pair_turn_limit INTEGER NOT NULL CHECK (pair_turn_limit BETWEEN 1 AND 50),
            task_turn_limit INTEGER NOT NULL CHECK (task_turn_limit BETWEEN 5 AND 200),
            worktree_policy TEXT NOT NULL CHECK (worktree_policy IN ('sempre','paralelo','nunca'))
        );

CREATE TABLE orch_layers (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL CHECK (id <> 'voce'),
            name TEXT NOT NULL,
            description TEXT NOT NULL,
            position INTEGER NOT NULL,
            kind TEXT NOT NULL CHECK (kind IN ('planejar','implementar','revisar','pesquisar','livre')),
            instructions TEXT NOT NULL CHECK (length(instructions) <= 4000),
            PRIMARY KEY (project_id, id)
        );

CREATE TABLE orch_teams (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL,
            name TEXT NOT NULL,
            position INTEGER NOT NULL,
            leader_agent TEXT,
            instructions TEXT NOT NULL DEFAULT '' CHECK (length(instructions) <= 4000),
            final_validation TEXT NOT NULL DEFAULT 'manual' CHECK (final_validation IN ('manual','automatica')),
            start_x REAL,
            start_y REAL,
            end_x REAL,
            end_y REAL,
            judge_full_flow INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY (project_id, id)
        );

CREATE TABLE orch_placements (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            agent_id TEXT NOT NULL,
            team_id TEXT NOT NULL,
            layer_id TEXT NOT NULL,
            instructions TEXT NOT NULL CHECK (length(instructions) <= 4000),
            max_instances INTEGER NOT NULL CHECK (max_instances BETWEEN 1 AND 4),
            pos_x REAL NOT NULL DEFAULT 300.0,
            pos_y REAL NOT NULL DEFAULT 120.0,
            criteria TEXT NOT NULL DEFAULT '' CHECK (length(criteria) <= 4000),
            max_worktrees INTEGER CHECK (max_worktrees IS NULL OR max_worktrees BETWEEN 1 AND 4),
            PRIMARY KEY (project_id, agent_id),
            FOREIGN KEY (project_id, team_id) REFERENCES orch_teams(project_id, id),
            FOREIGN KEY (project_id, layer_id) REFERENCES orch_layers(project_id, id)
        );

CREATE TABLE orch_flow_gateways (
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            id TEXT NOT NULL CHECK (id LIKE 'gw-%'),
            team_id TEXT NOT NULL,
            kind TEXT NOT NULL CHECK (kind IN ('paralelo','exclusivo')),
            pos_x REAL NOT NULL,
            pos_y REAL NOT NULL,
            PRIMARY KEY (project_id, id),
            FOREIGN KEY (project_id, team_id) REFERENCES orch_teams(project_id, id) ON DELETE CASCADE
        );

CREATE TABLE orch_flow_edges (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
            team_id TEXT NOT NULL,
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
            instructions TEXT NOT NULL DEFAULT '' CHECK (length(instructions) <= 4000),
            position INTEGER NOT NULL,
            CHECK (from_node <> to_node),
            CHECK (to_node <> '__inicio'),
            CHECK (from_node <> '__fim'),
            CHECK ((action = 'escalar') = (to_node = '__fim')),
            UNIQUE (project_id, team_id, from_node, to_node),
            FOREIGN KEY (project_id, team_id) REFERENCES orch_teams(project_id, id) ON DELETE CASCADE
        );

CREATE TABLE ephemeral_rooms (
            id TEXT PRIMARY KEY,
            kind TEXT NOT NULL CHECK (kind IN ('chat','channel')),
            title TEXT NOT NULL,
            project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL,
            members TEXT NOT NULL DEFAULT '[]',
            instructions TEXT NOT NULL DEFAULT '',
            auto_cleanup_hours INTEGER,
            created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            last_activity_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
        , is_temporary INTEGER NOT NULL DEFAULT 1, provider_id TEXT, model TEXT, reasoning_effort TEXT);

CREATE TABLE ephemeral_messages (
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            room_id TEXT NOT NULL REFERENCES ephemeral_rooms(id) ON DELETE CASCADE,
            from_agent TEXT NOT NULL,
            to_agent TEXT NOT NULL,
            text TEXT NOT NULL,
            activity TEXT,
            usage TEXT,
            created_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER))
        );

CREATE TABLE ephemeral_sessions (
            room_id TEXT NOT NULL REFERENCES ephemeral_rooms(id) ON DELETE CASCADE,
            agent TEXT NOT NULL,
            session_id TEXT NOT NULL,
            updated_at INTEGER NOT NULL DEFAULT (CAST(unixepoch('subsec') * 1000 AS INTEGER)),
            PRIMARY KEY (room_id, agent)
        );

CREATE TABLE conversation_reads (
            project_id INTEGER REFERENCES projects(id) ON DELETE CASCADE,
            kind TEXT NOT NULL CHECK (kind IN ('channel','thread','room')),
            reference TEXT NOT NULL,
            last_read_at INTEGER NOT NULL
        );

CREATE TABLE task_card_updates (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             execution_id INTEGER NOT NULL REFERENCES task_executions(id) ON DELETE CASCADE,
             sent_at INTEGER NOT NULL,
             agent TEXT NOT NULL,
             moment TEXT NOT NULL,
             criteria_done INTEGER NOT NULL,
             stages_done INTEGER NOT NULL,
             face TEXT NOT NULL
         );

CREATE TABLE ephemeral_runs (
            room_id TEXT PRIMARY KEY REFERENCES ephemeral_rooms(id) ON DELETE CASCADE,
            text TEXT NOT NULL,
            cwd_override TEXT,
            execution_mode TEXT,
            agent_id TEXT,
            agent_name TEXT,
            provider_id TEXT,
            model TEXT,
            state TEXT NOT NULL CHECK (state IN ('em_andamento','interrompido')),
            started_at INTEGER NOT NULL DEFAULT 0,
            ended_at INTEGER
        , partial_text TEXT, partial_activity TEXT, partial_posted INTEGER NOT NULL DEFAULT 0);

CREATE UNIQUE INDEX projects_one_selected ON projects(selected) WHERE selected = 1;

CREATE INDEX messages_by_project ON messages(project_id, id);

CREATE INDEX backlog_items_by_position ON backlog_items(project_id, position);

CREATE INDEX backlog_items_by_sprint ON backlog_items(project_id, sprint_id);

CREATE UNIQUE INDEX sprints_one_active ON sprints(project_id) WHERE status = 'ativa';

CREATE UNIQUE INDEX projects_one_pinned ON projects(pinned) WHERE pinned = 1;

CREATE UNIQUE INDEX channels_project_team_unique
    ON channels(project_id, team_id)
    WHERE team_id IS NOT NULL;

CREATE INDEX orch_handoffs_by_project ON orch_handoffs(project_id, id);

CREATE INDEX orch_runs_by_project ON orch_runs(project_id, state);

CREATE INDEX permission_results_by_project ON permission_results(project_id, id);

CREATE UNIQUE INDEX artifacts_by_item ON artifacts(project_id, item_id);

CREATE INDEX queued_requests_by_position ON queued_requests(position, id);

CREATE INDEX flow_queue_by_session ON flow_queue(project_id, agent, id);

CREATE INDEX usage_records_by_occurred_at ON usage_records(occurred_at);

CREATE INDEX usage_records_by_provider ON usage_records(provider_id, occurred_at);

CREATE INDEX usage_records_by_agent ON usage_records(agent_id, occurred_at);

CREATE INDEX usage_records_by_project ON usage_records(project_id, occurred_at);

CREATE UNIQUE INDEX usage_records_by_prompt_id ON usage_records(prompt_id) WHERE prompt_id IS NOT NULL;

CREATE INDEX turn_work_steps_by_session
        ON turn_work_steps(project_id, agent, session_key, created_at);

CREATE INDEX turn_work_steps_by_card
        ON turn_work_steps(project_id, card_id, created_at)
        WHERE card_id IS NOT NULL;

CREATE INDEX project_memories_by_project
        ON project_memories(project_id, updated_at DESC);

CREATE INDEX memory_edges_by_project
        ON memory_edges(project_id, source_node);

CREATE INDEX orchestration_events_by_project
        ON orchestration_events(project_id, created_at DESC);

CREATE INDEX learning_suggestions_by_project_status
        ON learning_suggestions(project_id, status, created_at DESC);

CREATE INDEX task_executions_by_item ON task_executions(project_id, item_id, id);

CREATE INDEX decisions_open ON decisions(resolved_at);

CREATE INDEX decisions_by_item ON decisions(project_id, item_id);

CREATE INDEX messages_by_item ON messages(project_id, item_id);

CREATE INDEX artifact_documents_by_item ON artifact_documents(project_id, item_id);

CREATE INDEX messages_by_project_channel ON messages (project_id, channel_id, id);

CREATE INDEX messages_by_project_item ON messages (project_id, item_id, id);

CREATE INDEX orch_events_by_project ON orch_events (project_id, id DESC);

CREATE INDEX orch_events_by_item ON orch_events (project_id, item_id, id DESC);

CREATE INDEX pty_workspace_sessions_order
            ON pty_workspace_sessions (position, created_at);

CREATE INDEX idx_artifact_groups_project
            ON artifact_groups(project_id, sort_order, updated_at DESC);

CREATE INDEX idx_quick_runs_project
            ON quick_runs(project_id, updated_at DESC);

CREATE INDEX idx_artifact_versions_doc
            ON artifact_versions(project_id, artifact_id, created_at DESC);

CREATE UNIQUE INDEX orch_flow_start
            ON orch_flow_edges(project_id, team_id)
            WHERE from_node = '__inicio';

CREATE INDEX ephemeral_messages_by_room
            ON ephemeral_messages(room_id, id);

CREATE UNIQUE INDEX conversation_reads_key
            ON conversation_reads(kind, COALESCE(project_id, 0), reference);

CREATE INDEX orch_handoffs_by_item ON orch_handoffs(project_id, item_id) WHERE item_id IS NOT NULL;

CREATE INDEX messages_unread_idx ON messages(project_id, item_id, channel_id, created_at);

CREATE INDEX backlog_items_top_level ON backlog_items(project_id, "column") WHERE parent IS NULL;

CREATE INDEX task_card_updates_by_execution ON task_card_updates(execution_id, id);

CREATE INDEX memory_edges_by_target ON memory_edges(project_id, target_node);

CREATE INDEX ephemeral_runs_by_state
            ON ephemeral_runs(state);

CREATE TRIGGER search_projects_ai AFTER INSERT ON projects BEGIN
        INSERT INTO search_projects_fts(rowid, name, description, path, origin_repo)
        VALUES (NEW.id, COALESCE(NEW.name, ''), COALESCE(NEW.description, ''), COALESCE(NEW.path, ''), COALESCE(NEW.origin_repo, ''));
    END;

CREATE TRIGGER search_projects_au AFTER UPDATE ON projects BEGIN
        DELETE FROM search_projects_fts WHERE rowid = OLD.id;
        INSERT INTO search_projects_fts(rowid, name, description, path, origin_repo)
        VALUES (NEW.id, COALESCE(NEW.name, ''), COALESCE(NEW.description, ''), COALESCE(NEW.path, ''), COALESCE(NEW.origin_repo, ''));
    END;

CREATE TRIGGER search_projects_ad AFTER DELETE ON projects BEGIN
        DELETE FROM search_projects_fts WHERE rowid = OLD.id;
    END;

CREATE TRIGGER search_cards_ai AFTER INSERT ON backlog_items BEGIN
        INSERT INTO search_cards_fts(rowid, code, title, description, tags)
        VALUES (
            NEW.rowid,
            COALESCE(NEW.id, ''),
            COALESCE(NEW.title, ''),
            COALESCE(NEW.description, ''),
            trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '"', ' '), ',', ' '))
        );
    END;

CREATE TRIGGER search_cards_au AFTER UPDATE ON backlog_items BEGIN
        DELETE FROM search_cards_fts WHERE rowid = OLD.rowid;
        INSERT INTO search_cards_fts(rowid, code, title, description, tags)
        VALUES (
            NEW.rowid,
            COALESCE(NEW.id, ''),
            COALESCE(NEW.title, ''),
            COALESCE(NEW.description, ''),
            trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '"', ' '), ',', ' '))
        );
    END;

CREATE TRIGGER search_cards_ad AFTER DELETE ON backlog_items BEGIN
        DELETE FROM search_cards_fts WHERE rowid = OLD.rowid;
    END;

CREATE TRIGGER search_messages_ai AFTER INSERT ON messages BEGIN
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

CREATE TRIGGER search_messages_au AFTER UPDATE OF text, from_agent, to_agent, task_result ON messages BEGIN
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

CREATE TRIGGER search_messages_ad AFTER DELETE ON messages BEGIN
        DELETE FROM search_messages_fts WHERE rowid = OLD.id;
    END;

CREATE TRIGGER search_plans_ai AFTER INSERT ON artifacts BEGIN
        INSERT INTO search_plans_fts(rowid, title, summary, detail, tags)
        VALUES (
            NEW.rowid,
            COALESCE(NEW.title, ''),
            COALESCE(NEW.summary, ''),
            COALESCE(NEW.detail, ''),
            trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '"', ' '), ',', ' '))
        );
    END;

CREATE TRIGGER search_plans_au AFTER UPDATE ON artifacts BEGIN
        DELETE FROM search_plans_fts WHERE rowid = OLD.rowid;
        INSERT INTO search_plans_fts(rowid, title, summary, detail, tags)
        VALUES (
            NEW.rowid,
            COALESCE(NEW.title, ''),
            COALESCE(NEW.summary, ''),
            COALESCE(NEW.detail, ''),
            trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '"', ' '), ',', ' '))
        );
    END;

CREATE TRIGGER search_plans_ad AFTER DELETE ON artifacts BEGIN
        DELETE FROM search_plans_fts WHERE rowid = OLD.rowid;
    END;

CREATE TRIGGER search_artifacts_ad AFTER DELETE ON artifact_documents BEGIN
        DELETE FROM search_artifacts_fts WHERE rowid = OLD.rowid;
    END;

CREATE TRIGGER search_memories_ai AFTER INSERT ON project_memories BEGIN
        INSERT INTO search_memories_fts(rowid, fact, source)
        VALUES (NEW.rowid, COALESCE(NEW.fact, ''), COALESCE(NEW.source, ''));
    END;

CREATE TRIGGER search_memories_au AFTER UPDATE ON project_memories BEGIN
        DELETE FROM search_memories_fts WHERE rowid = OLD.rowid;
        INSERT INTO search_memories_fts(rowid, fact, source)
        VALUES (NEW.rowid, COALESCE(NEW.fact, ''), COALESCE(NEW.source, ''));
    END;

CREATE TRIGGER search_memories_ad AFTER DELETE ON project_memories BEGIN
        DELETE FROM search_memories_fts WHERE rowid = OLD.rowid;
    END;

CREATE TRIGGER conversation_reads_room_deleted AFTER DELETE ON ephemeral_rooms BEGIN
            DELETE FROM conversation_reads WHERE kind = 'room' AND reference = OLD.id;
        END;

CREATE TRIGGER search_artifacts_ai AFTER INSERT ON artifact_documents BEGIN
             INSERT INTO search_artifacts_fts(rowid, title, summary, body, tags) SELECT NEW.rowid,
         COALESCE(NEW.title, ''),
         COALESCE(NEW.summary, ''),
         COALESCE(NEW.body, '') || ' ' || COALESCE(NEW.source_url, '') || ' ' || COALESCE((
    SELECT group_concat(COALESCE(json_extract(tab.value, '$.title'), '') || ' ' || COALESCE(json_extract(tab.value, '$.body'), ''), ' ')
    FROM json_each(CASE WHEN json_valid(NEW.tabs) THEN NEW.tabs ELSE '[]' END) AS tab
    WHERE tab.key > 0
), ''),
         trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '"', ' '), ',', ' '));
         END;

CREATE TRIGGER search_artifacts_au AFTER UPDATE ON artifact_documents BEGIN
             DELETE FROM search_artifacts_fts WHERE rowid = OLD.rowid;
             INSERT INTO search_artifacts_fts(rowid, title, summary, body, tags) SELECT NEW.rowid,
         COALESCE(NEW.title, ''),
         COALESCE(NEW.summary, ''),
         COALESCE(NEW.body, '') || ' ' || COALESCE(NEW.source_url, '') || ' ' || COALESCE((
    SELECT group_concat(COALESCE(json_extract(tab.value, '$.title'), '') || ' ' || COALESCE(json_extract(tab.value, '$.body'), ''), ' ')
    FROM json_each(CASE WHEN json_valid(NEW.tabs) THEN NEW.tabs ELSE '[]' END) AS tab
    WHERE tab.key > 0
), ''),
         trim(replace(replace(replace(replace(COALESCE(NEW.tags, ''), '[', ' '), ']', ' '), '"', ' '), ',', ' '));
         END;
