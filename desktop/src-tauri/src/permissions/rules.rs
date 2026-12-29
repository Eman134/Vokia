use std::collections::HashMap;

use tauri::{AppHandle, Emitter, Manager};

use crate::claude::{PermissionRequest, PermissionVerdict};
use crate::db::{
    root_command, ApprovalHistory, Db, DbError, DbState, SETTING_DEFAULT_EXECUTION_MODE,
    SETTING_PROJECT_EXECUTION_MODES,
};
use crate::events::{Agent, AgentState, PermissionOutcome, VokiaEvent, EVENT_NAME};
use crate::orchestrator::now_millis;

use super::broker::Answer;
use super::command_risk::runs_other_commands;
use super::mode::ExecutionMode;
use super::scope::{ExecutionOrigin, ExecutionScope};

pub(super) const COMMAND_FIELD: &str = "command";
pub(super) const PATH_FIELD: &str = "file_path";
const APPROVAL_SEPARATOR: char = '\u{1f}';
const ROOT_GRANT_PREFIX: &str = "root:";
const ROOT_RULE_SUFFIX: &str = " *";
const ALWAYS_SUGGESTION_MIN_APPROVALS: u32 = 3;
const DENIAL_SUGGESTION_WINDOW_MS: u64 = 7 * 24 * 60 * 60 * 1000;

pub(super) fn deciding_scope(
    modes: &HashMap<ExecutionScope, ExecutionMode>,
    origin: &ExecutionOrigin,
) -> Option<ExecutionScope> {
    origin.scopes().into_iter().find(|scope| modes.contains_key(scope))
}

// Padrão salvo do projeto e, sem ele, o global; vale antes de a interface carregar o projeto.
pub(super) fn stored_mode(app: &AppHandle, project_id: i64) -> ExecutionMode {
    let db_state = app.state::<DbState>();
    let Some(settings) = db_state.db().and_then(|db| db.load_settings().ok()) else {
        return ExecutionMode::default();
    };
    settings
        .get(SETTING_PROJECT_EXECUTION_MODES)
        .and_then(|raw| serde_json::from_str::<HashMap<String, ExecutionMode>>(raw).ok())
        .and_then(|modes| modes.get(&project_id.to_string()).copied())
        .or_else(|| {
            let raw = settings.get(SETTING_DEFAULT_EXECUTION_MODE)?;
            serde_json::from_value(raw.as_str().into()).ok()
        })
        .unwrap_or_default()
}

pub(super) fn answer_outcome(answer: &Answer) -> PermissionOutcome {
    match answer {
        Answer::Allow { .. } => PermissionOutcome::Allowed,
        Answer::Deny { .. } | Answer::Closed => PermissionOutcome::Denied,
    }
}

pub(super) fn verdict_of(answer: Option<Answer>) -> PermissionVerdict {
    match answer {
        Some(Answer::Allow { .. }) => PermissionVerdict::Allow,
        Some(Answer::Deny { reason }) => PermissionVerdict::Deny(reason),
        Some(Answer::Closed) | None => PermissionVerdict::Deny(None),
    }
}

pub(super) fn record_answer(
    app: &AppHandle,
    db: &Db,
    project_id: i64,
    tool: &str,
    target: &str,
    root: Option<&str>,
    answer: Option<&Answer>,
) {
    let recorded = now_millis()
        .map_err(|error| error.to_string())
        .and_then(|time| {
            store_answer(db, project_id, tool, target, root, time, answer).map_err(|error| error.to_string())
        });
    if let Err(message) = recorded {
        let _ = app.emit(EVENT_NAME, VokiaEvent::Error { message });
    }
}

fn store_answer(
    db: &Db,
    project_id: i64,
    tool: &str,
    target: &str,
    root: Option<&str>,
    time: u64,
    answer: Option<&Answer>,
) -> Result<(), DbError> {
    // Threads sem projeto usam project_id = 0 e não possuem linha em `projects` (evita FOREIGN KEY constraint failed).
    if project_id <= 0 {
        return Ok(());
    }
    match answer {
        Some(Answer::Allow { always, root: by_root }) => {
            db.record_approval(project_id, tool, target, root, time)?;
            if *always {
                match root.filter(|_| *by_root) {
                    Some(root) => {
                        db.save_permission_rule(project_id, tool, &format!("{root}{ROOT_RULE_SUFFIX}"), time)?
                    }
                    None => db.save_permission_rule(project_id, tool, target, time)?,
                }
            }
            Ok(())
        }
        Some(Answer::Deny { .. }) => db.record_denial(project_id, tool, target, time),
        Some(Answer::Closed) | None => Ok(()),
    }
}

// Regra do projeto vale só para o projeto em que foi criada: o filtro é por project_id.
pub(super) fn rule_allows(app: &AppHandle, project_id: i64, tool: &str, target: &str) -> bool {
    if project_id <= 0 {
        return false;
    }
    let db_state = app.state::<DbState>();
    // Falha ao ler a regra não aprova: o pedido segue para o usuário.
    db_state
        .db()
        .is_some_and(|db| db.has_permission_rule(project_id, tool, target).unwrap_or(false))
}

// Só o que o usuário costuma aceitar e não recusou na janela recente recebe a sugestão.
pub(super) fn suggests_always(history: &ApprovalHistory, now: u64) -> bool {
    history.approved >= ALWAYS_SUGGESTION_MIN_APPROVALS
        && history
            .last_denied_at
            .is_none_or(|denied| now.saturating_sub(denied) >= DENIAL_SUGGESTION_WINDOW_MS)
}

// Na thread quem mostra a espera é o próprio pedido: ninguém devolveria o agente a "livre" no projeto.
pub(super) fn emit_agent_state(app: &AppHandle, agent: &Agent, state: AgentState, origin: &ExecutionOrigin) {
    if !origin.in_project_conversation() {
        return;
    }
    let (project_id, item_id) = (origin.project_id, origin.item_id.as_deref());
    crate::orchestrator::record_agent_state(app, project_id, agent, state, item_id);
    let _ = app.emit(
        EVENT_NAME,
        VokiaEvent::AgentState {
            agent: agent.clone(),
            state,
            project_id: Some(project_id),
            channel_id: crate::orchestrator::agent_channel(app, project_id, agent, item_id),
            item_id: item_id.map(str::to_string),
        },
    );
}

// Só pedidos com campo de comando têm comando raiz; caminho de arquivo não é comando.
pub(super) fn root_of(request: &PermissionRequest) -> Option<String> {
    request.input.get(COMMAND_FIELD)?;
    root_command(&target_of(request))
        .filter(|root| !runs_other_commands(root))
        .map(str::to_string)
}

pub(super) fn root_grant_key(request: &PermissionRequest) -> Option<String> {
    root_of(request).map(|root| format!("{ROOT_GRANT_PREFIX}{}{APPROVAL_SEPARATOR}{root}", request.tool))
}

pub(super) fn approval_key(request: &PermissionRequest) -> String {
    format!("{}{APPROVAL_SEPARATOR}{}", request.tool, detail(request))
}

// Espaços e quebras de linha não mudam o pedido: a contagem e a regra usam a forma colapsada.
pub(super) fn target_of(request: &PermissionRequest) -> String {
    detail(request).split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn detail(request: &PermissionRequest) -> String {
    [COMMAND_FIELD, PATH_FIELD]
        .iter()
        .find_map(|field| request.input.get(field).and_then(|value| value.as_str()))
        .map_or_else(|| request.input.to_string(), str::to_string)
}
