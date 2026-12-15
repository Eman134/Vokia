
pub(super) const ITEM_COLUMNS: &str = "id, public_id, title, \"type\", state, stage, triage_step, parent, feature, \
    description, plan, who, \"by\", is_new, \"column\", priority, estimate, effort, tags, tasks, criteria, \
    questions, links, activity, children_total, children_done, origin, branch, worktree_path, \
    closed_by, closed_at, auto_attempts, plan_note, sprint_id, cycle_started_at, user_request, review_gate, execution_style, \
    workspace_mode";

pub(super) const UPSERT_ITEM_SQL: &str = "INSERT INTO backlog_items (project_id, id, public_id, title, \"type\", state, \
    stage, triage_step, parent, feature, description, plan, who, \"by\", is_new, \"column\", \
    priority, estimate, effort, tags, tasks, criteria, questions, links, activity, children_total, \
    children_done, origin, plan_note, sprint_id, closed_at, execution_style, position) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, \
    ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, \
    CASE WHEN ?16 = 'Done' THEN COALESCE(?31, CAST(unixepoch('subsec') * 1000 AS INTEGER)) ELSE NULL END, \
    ?32, \
    (SELECT COALESCE(MAX(position), 0) + 1 FROM backlog_items WHERE project_id = ?1)) \
    ON CONFLICT(project_id, id) DO UPDATE SET \
    public_id = COALESCE(excluded.public_id, backlog_items.public_id), \
    title = excluded.title, \"type\" = excluded.\"type\", state = excluded.state, \
    stage = excluded.stage, triage_step = excluded.triage_step, parent = excluded.parent, \
    feature = excluded.feature, description = excluded.description, plan = excluded.plan, \
    who = excluded.who, \"by\" = excluded.\"by\", is_new = excluded.is_new, \
    \"column\" = excluded.\"column\", priority = excluded.priority, estimate = excluded.estimate, \
    effort = COALESCE(excluded.effort, backlog_items.effort), \
    tags = excluded.tags, tasks = excluded.tasks, criteria = excluded.criteria, \
    questions = excluded.questions, links = excluded.links, activity = excluded.activity, \
    children_total = excluded.children_total, children_done = excluded.children_done, \
    plan_note = excluded.plan_note, \
    sprint_id = COALESCE(excluded.sprint_id, backlog_items.sprint_id), \
    execution_style = COALESCE(excluded.execution_style, backlog_items.execution_style), \
    closed_at = CASE \
        WHEN excluded.\"column\" = 'Done' THEN \
            CASE \
                WHEN backlog_items.\"column\" = 'Done' AND backlog_items.closed_at IS NOT NULL THEN backlog_items.closed_at \
                ELSE COALESCE(excluded.closed_at, CAST(unixepoch('subsec') * 1000 AS INTEGER)) \
            END \
        ELSE NULL \
    END";

pub(super) const INSERT_CARD_SQL: &str = "INSERT INTO backlog_items (project_id, id, title, \"type\", state, \
    is_new, \"column\", who, \"by\", description, origin, activity, links, position, user_request) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)";

pub(super) const INSERT_PLAN_CARD_SQL: &str = "INSERT INTO backlog_items (project_id, id, title, \"type\", state, \
    parent, is_new, \"column\", who, \"by\", description, origin, activity, position) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, \
    (SELECT COALESCE(MAX(position), 0) + 1 FROM backlog_items WHERE project_id = ?1)) \
    ON CONFLICT(project_id, id) DO NOTHING";

// Sem filho ativo, total e feitos ficam nulos juntos: item_from_row recusa um sem o outro.
pub(super) const REFRESH_CHILDREN_SQL: &str = "UPDATE backlog_items SET \
    children_total = (SELECT NULLIF(COUNT(*), 0) FROM backlog_items AS child \
        WHERE child.project_id = ?1 AND child.parent = ?2 AND child.archived_at IS NULL), \
    children_done = (SELECT CASE WHEN COUNT(*) = 0 THEN NULL ELSE SUM(child.\"column\" IN (?3, ?4)) END \
        FROM backlog_items AS child \
        WHERE child.project_id = ?1 AND child.parent = ?2 AND child.archived_at IS NULL) \
    WHERE project_id = ?1 AND id = ?2";

pub(super) const UPSERT_PLAN_SQL: &str = "INSERT INTO item_plans (project_id, item_id, state, text, plan_id, \
    plan_name, plan_meta, agent, linked_at) \
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, CAST(unixepoch('subsec') * 1000 AS INTEGER)) \
    ON CONFLICT(project_id, item_id) DO UPDATE SET state = excluded.state, text = excluded.text, \
    plan_id = excluded.plan_id, plan_name = excluded.plan_name, plan_meta = excluded.plan_meta, \
    agent = excluded.agent, linked_at = excluded.linked_at";
