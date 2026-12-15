
// Fluxo por agente dentro do time: cada seta liga dois agentes do mesmo time, ou o início a um agente, ou um agente ao fim.
// A seta de início é única por time e o líder do time é o destino dela.
pub(super) const FLOW_SCHEMA: &str = "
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
pub(super) const FLOW_FROM_RULES_SQL: &str = "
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
pub(super) const FLOW_START_FROM_LEADERS_SQL: &str = "
    INSERT INTO orch_flow_edges (team_id, from_node, to_node, when_event, action, kind, position)
        SELECT t.id, '{start}', t.leader_agent, 'plano_aprovado', 'delegar', 'planejar',
            (SELECT COALESCE(MAX(e.position) + 1, 0) FROM orch_flow_edges e WHERE e.team_id = t.id)
        FROM orch_teams t
        WHERE t.leader_agent IS NOT NULL
          AND EXISTS (SELECT 1 FROM orch_placements p WHERE p.team_id = t.id AND p.agent_id = t.leader_agent);
";

// Grade da tela: y por ordem da camada (120 + 150 por camada) e x em passos de 268 a partir de 300 entre os agentes do time na camada.
pub(super) const FLOW_POSITIONS_SQL: &str = "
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
pub(super) const TASK_STAGE_SCHEMA: &str = "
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
