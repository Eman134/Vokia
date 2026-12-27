use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;
use tokio::time::timeout;

use crate::db::{
    anchored_channel, PermissionResult, SETTING_DEFAULT_EXECUTION_MODE, SETTING_PROJECT_EXECUTION_MODES,
};
use crate::agents::AgentRegistry;
use crate::claude::{PermissionRequest, PermissionVerdict};
use crate::commands::prototype::inspections_dir;
use crate::db::{root_command, ApprovalHistory, Db, DbError, DbState};
use crate::events::{Agent, AgentState, PermissionOutcome, VokiaEvent, EVENT_NAME};
use crate::orchestrator::{base_agent, now_millis};
use crate::projects::worktree::project_worktrees_dir;
use super::mode::ExecutionMode;
use super::scope::{ExecutionOrigin, ExecutionScope};
use super::planning::{planning_outcome, PlanningOutcome, PLANNING_DENIAL};
use super::risk::{is_demanding, is_prototype_allowed};

pub const PERMISSION_WAIT_LIMIT: Duration = Duration::from_secs(300);
pub(super) const COMMAND_FIELD: &str = "command";
pub(super) const PATH_FIELD: &str = "file_path";
const APPROVAL_SEPARATOR: char = '\u{1f}';
const ROOT_GRANT_PREFIX: &str = "root:";
const ROOT_RULE_SUFFIX: &str = " *";
const ALWAYS_SUGGESTION_MIN_APPROVALS: u32 = 3;
const DENIAL_SUGGESTION_WINDOW_MS: u64 = 7 * 24 * 60 * 60 * 1000;

#[derive(Debug)]
pub enum PermissionError {
    Unknown,
    Poisoned,
}

impl fmt::Display for PermissionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PermissionError::Unknown => write!(f, "Este pedido de permissão não existe mais."),
            PermissionError::Poisoned => write!(f, "O controle de permissões ficou inconsistente."),
        }
    }
}

#[derive(Clone)]
pub enum Answer {
    Allow { always: bool, root: bool },
    // O motivo só segue ao agente; nunca vai ao banco, ao console nem a evento.
    Deny { reason: Option<String> },
    // Sessão encerrada pelo app: negado, mas não é uma recusa do usuário.
    Closed,
}

#[derive(Default)]
pub struct PermissionBroker {
    pending: Mutex<HashMap<String, PendingPermission>>,
    // Modo escolhido em cada escopo: só em memória, então volta ao padrão salvo a cada abertura do app.
    modes: Mutex<HashMap<ExecutionScope, ExecutionMode>>,
    // Modo que o escopo tinha ao entrar no planejamento: aprovar o plano volta a ele.
    before_planning: Mutex<HashMap<ExecutionScope, ExecutionMode>>,
    // Projetos com o editor de protótipo aberto: libera alterações em protótipos e pastas temporárias.
    prototype_mode: Mutex<HashSet<i64>>,
}

struct PendingPermission {
    agent: Agent,
    origin: ExecutionOrigin,
    // O modo auto, ao ser ligado, só aprova os pendentes que ele aprovaria sozinho.
    demanding: bool,
    sender: oneshot::Sender<Answer>,
}

#[derive(Clone)]
pub struct PermissionGate<'a> {
    pub app: &'a AppHandle,
    pub broker: &'a PermissionBroker,
    pub agent: Agent,
    pub project_id: i64,
    pub item_id: Option<String>,
    // Thread avulsa de origem: o pedido aparece só nela.
    pub room_id: Option<String>,
    pub granted: &'a Mutex<HashSet<String>>,
    pub grant_per_session: bool,
}

impl PermissionGate<'_> {
    fn origin(&self) -> ExecutionOrigin {
        let item_id = self.item_id.as_deref();
        ExecutionOrigin {
            project_id: self.project_id,
            item_id: self.item_id.clone(),
            channel_id: self
                .room_id
                .is_none()
                .then(|| crate::orchestrator::agent_channel(self.app, self.project_id, &self.agent, item_id))
                .flatten(),
            room_id: self.room_id.clone(),
        }
    }

    pub async fn decide(self, request: PermissionRequest) -> PermissionVerdict {
        let origin = self.origin();
        let mode = self.broker.mode(self.app, &origin);
        if mode != ExecutionMode::Planning
            && rule_allows(self.app, self.project_id, &request.tool, &target_of(&request))
        {
            self.announce_by_rule(detail(&request), None);
            return PermissionVerdict::Allow;
        }
        let proj_root = project_root(self.app, self.project_id);
        let wt_root = worktrees_root(self.app, self.project_id);
        let always_proto_roots = prototype_always_roots(self.app, self.project_id, proj_root.as_deref());
        let mode_proto_roots = prototype_temp_roots();
        let in_prototype_mode = self.broker.is_prototype_mode(self.project_id)
            || is_prototype_thread(self.app, self.project_id, self.item_id.as_deref());
        let project_roots: Vec<String> = proj_root.iter().cloned().chain(wt_root.iter().cloned()).collect();
        if is_prototype_allowed(
            &request.tool,
            &request.input,
            in_prototype_mode,
            &always_proto_roots,
            &mode_proto_roots,
            &project_roots,
        ) {
            self.announce_by_rule(detail(&request), None);
            return PermissionVerdict::Allow;
        }
        match mode {
            ExecutionMode::Bypass => return self.approve_by_mode(&request, mode),
            ExecutionMode::Planning => match planning_outcome(&request.tool, &request.input) {
                PlanningOutcome::Allow => return self.approve_by_mode(&request, mode),
                PlanningOutcome::Deny => {
                    let locale = crate::i18n::locale_from_app(self.app);
                    return PermissionVerdict::Deny(Some(crate::i18n::text(locale, PLANNING_DENIAL).to_string()));
                }
                PlanningOutcome::Ask => {}
            },
            ExecutionMode::Auto | ExecutionMode::Manual => {}
        }
        let granted_roots: Vec<String> = always_proto_roots.into_iter().chain(agent_extra_dirs(self.app, &self.agent)).collect();
        let demanding = is_demanding(&request.tool, &request.input, proj_root.as_deref(), wt_root.as_deref(), &granted_roots);
        if mode == ExecutionMode::Auto && !demanding {
            return self.approve_by_mode(&request, mode);
        }
        let approval = approval_key(&request);
        let root_grant = root_grant_key(&request);
        if self.grant_per_session
            && (self.is_granted(&approval) || root_grant.as_deref().is_some_and(|key| self.is_granted(key)))
        {
            return PermissionVerdict::Allow;
        }
        let (verdict, root) = self
            .broker
            .request(
                self.app,
                self.agent.clone(),
                origin,
                request,
                demanding,
            )
            .await;
        if verdict == PermissionVerdict::Allow && self.grant_per_session {
            match root_grant.filter(|_| root) {
                Some(key) => self.remember(key),
                None => self.remember(approval),
            }
        }
        verdict
    }

    // Aprovação automática: por regra salva (`mode` None) ou pelo modo de execução.
    fn announce_by_rule(&self, detail: String, mode: Option<ExecutionMode>) {
        // O aviso é uma linha da conversa de canal ou card; a thread avulsa tem a própria lista de atividade.
        if self.room_id.is_some() {
            return;
        }
        let item_id = self.item_id.as_deref();
        let channel_id = crate::orchestrator::agent_channel(self.app, self.project_id, &self.agent, item_id);
        let _ = self.app.emit(
            EVENT_NAME,
            VokiaEvent::PermissionByRule {
                agent: self.agent.clone(),
                detail,
                project_id: Some(self.project_id),
                bypass: mode == Some(ExecutionMode::Bypass),
                mode,
                channel_id: anchored_channel(channel_id, item_id),
                item_id: item_id.map(str::to_string),
            },
        );
    }

    fn approve_by_mode(&self, request: &PermissionRequest, mode: ExecutionMode) -> PermissionVerdict {
        self.announce_by_rule(detail(request), Some(mode));
        PermissionVerdict::Allow
    }

    // Lock envenenado vale como "não aprovado": o comando volta a ser perguntado.
    fn is_granted(&self, approval: &str) -> bool {
        self.granted
            .lock()
            .is_ok_and(|granted| granted.contains(approval))
    }

    fn remember(&self, approval: String) {
        if let Ok(mut granted) = self.granted.lock() {
            granted.insert(approval);
        }
    }
}

impl PermissionBroker {
    // Sem resposta no limite ou com falha ao avisar a tela, o resultado é negar.
    async fn request(
        &self,
        app: &AppHandle,
        agent: Agent,
        origin: ExecutionOrigin,
        request: PermissionRequest,
        demanding: bool,
    ) -> (PermissionVerdict, bool) {
        let (sender, receiver) = oneshot::channel();
        let entry = PendingPermission { agent: agent.clone(), origin: origin.clone(), demanding, sender };
        let ExecutionOrigin { project_id, channel_id, .. } = origin;
        let (item_id, room_id) = (origin.item_id.as_deref(), origin.room_id.as_deref());
        if self
            .register(&request.id, entry)
            .is_err()
        {
            return (PermissionVerdict::Deny(None), false);
        }
        let Ok(now) = now_millis() else {
            self.forget(&request.id);
            return (PermissionVerdict::Deny(None), false);
        };
        let command = detail(&request);
        let target = target_of(&request);
        let root = root_of(&request);
        let db_state = app.state::<DbState>();
        let db = db_state.db();
        // Falha ao ler o histórico não pode travar o pedido.
        let history = db
            .and_then(|db| db.approval_history(project_id, &request.tool, &target, root.as_deref()).ok())
            .unwrap_or_default();
        let event = VokiaEvent::Permission {
            id: request.id.clone(),
            agent: agent.clone(),
            tool: request.tool.clone(),
            detail: command.clone(),
            project_id: Some(project_id),
            expires_at: now + PERMISSION_WAIT_LIMIT.as_millis() as u64,
            approved_before: history.approved,
            suggest_always: suggests_always(&history, now),
            root_command: root.clone(),
            channel_id,
            item_id: item_id.map(str::to_string),
            room_id: room_id.map(str::to_string),
        };
        if app.emit(EVENT_NAME, event).is_err() {
            self.forget(&request.id);
            return (PermissionVerdict::Deny(None), false);
        }
        crate::shell::sync_user_attention(app, true);
        emit_agent_state(app, &agent, AgentState::Waiting, &origin);
        let (outcome, answer) = match timeout(PERMISSION_WAIT_LIMIT, receiver).await {
            Ok(Ok(answer)) => (answer_outcome(&answer), Some(answer)),
            Ok(Err(_)) => (PermissionOutcome::Denied, None),
            Err(_) => (PermissionOutcome::Expired, None),
        };
        self.forget(&request.id);
        crate::shell::sync_user_attention(app, false);
        if let Some(db) = db {
            record_answer(app, db, project_id, &request.tool, &target, root.as_deref(), answer.as_ref());
            if room_id.is_none() {
                // Falha ao gravar o histórico não muda a resposta já dada ao agente.
                let _ = db.record_permission_result(
                    project_id,
                    &PermissionResult {
                        agent: agent.as_str().to_string(),
                        detail: command.clone(),
                        outcome: outcome.as_str().to_string(),
                        time: now_millis().unwrap_or(now) as i64,
                        channel_id: anchored_channel(channel_id, item_id),
                        item_id: item_id.map(str::to_string),
                    },
                );
            }
        }
        // Sem este aviso o balão ficaria aberto depois de negado por tempo.
        let _ = app.emit(
            EVENT_NAME,
            VokiaEvent::PermissionClosed {
                id: request.id,
                project_id: Some(project_id),
                outcome,
            },
        );
        let next_state = if matches!(answer, Some(Answer::Closed)) {
            AgentState::Idle
        } else {
            AgentState::Thinking
        };
        emit_agent_state(app, &agent, next_state, &origin);
        let granted_root = matches!(answer, Some(Answer::Allow { root: true, .. }));
        (verdict_of(answer), granted_root)
    }

    pub fn answer(&self, id: &str, answer: Answer) -> Result<(), PermissionError> {
        let sender = self
            .pending
            .lock()
            .map_err(|_: PoisonError<_>| PermissionError::Poisoned)?
            .remove(id)
            .ok_or(PermissionError::Unknown)?
            .sender;
        // O receptor some quando o tempo esgota; a resposta tardia vira "não existe mais".
        sender.send(answer).map_err(|_| PermissionError::Unknown)
    }

    // Fechar as sessões de um projeto encerra na hora o que elas ainda perguntam ao usuário: negado, sem esperar o limite.
    pub fn deny_project(&self, project_id: i64) {
        let Ok(mut pending) = self.pending.lock() else {
            return;
        };
        let ids: Vec<String> = pending
            .iter()
            .filter(|(_, entry)| entry.origin.project_id == project_id)
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            if let Some(entry) = pending.remove(&id) {
                // O receptor some quando o tempo já esgotou; nesse caso não há o que negar.
                let _ = entry.sender.send(Answer::Closed);
            }
        }
    }

    pub fn has_pending(&self, project_id: i64, agent: &Agent) -> bool {
        self.pending.lock().is_ok_and(|pending| {
            pending.values().any(|entry| {
                entry.origin.in_project_conversation()
                    && entry.origin.project_id == project_id
                    && &entry.agent == agent
            })
        })
    }

    pub fn pending_count(&self) -> usize {
        self.pending.lock().map_or(0, |pending| pending.len())
    }

    fn register(
        &self,
        id: &str,
        entry: PendingPermission,
    ) -> Result<(), PermissionError> {
        self.pending
            .lock()
            .map_err(|_: PoisonError<_>| PermissionError::Poisoned)?
            .insert(id.to_string(), entry);
        Ok(())
    }

    // Prioridade: thread, card ou canal > projeto > padrão salvo.
    pub fn mode(&self, app: &AppHandle, origin: &ExecutionOrigin) -> ExecutionMode {
        let Ok(modes) = self.modes.lock() else {
            return ExecutionMode::Manual;
        };
        deciding_scope(&modes, origin)
            .and_then(|scope| modes.get(&scope).copied())
            .unwrap_or_else(|| stored_mode(app, origin.project_id))
    }

    pub fn set_prototype_mode(&self, project_id: i64, active: bool) -> Result<(), PermissionError> {
        let mut set = self
            .prototype_mode
            .lock()
            .map_err(|_: PoisonError<_>| PermissionError::Poisoned)?;
        if active {
            set.insert(project_id);
        } else {
            set.remove(&project_id);
        }
        Ok(())
    }

    pub fn is_prototype_mode(&self, project_id: i64) -> bool {
        self.prototype_mode
            .lock()
            .map(|set| set.contains(&project_id))
            .unwrap_or(false)
    }

    // O modo vale só para o escopo mais específico da origem. Bypass resolve como permitidos os pendentes que ele
    // governa e auto só os que aprovaria sozinho; sair do modo não mexe neles.
    pub fn set_mode(&self, app: &AppHandle, origin: ExecutionOrigin, mode: ExecutionMode) -> Result<(), PermissionError> {
        let current = self.mode(app, &origin);
        let scope = origin.scope();
        {
            let mut before = self
                .before_planning
                .lock()
                .map_err(|_: PoisonError<_>| PermissionError::Poisoned)?;
            if mode != ExecutionMode::Planning {
                before.remove(&scope);
            } else if current != ExecutionMode::Planning {
                before.insert(scope.clone(), current);
            }
        }
        self.modes
            .lock()
            .map_err(|_: PoisonError<_>| PermissionError::Poisoned)?
            .insert(scope.clone(), mode);
        match mode {
            ExecutionMode::Bypass => self.allow_pending(&scope, |_| true)?,
            ExecutionMode::Auto => self.allow_pending(&scope, |entry| !entry.demanding)?,
            ExecutionMode::Manual | ExecutionMode::Planning => {}
        }
        let _ = app.emit(EVENT_NAME, VokiaEvent::ExecutionModeChanged { origin: scope.into(), mode });
        Ok(())
    }

    // Plano aprovado: o escopo que planejava volta ao modo de antes. None quando já não estava planejando.
    pub fn leave_planning(&self, app: &AppHandle, origin: &ExecutionOrigin) -> Result<Option<ExecutionMode>, PermissionError> {
        if self.mode(app, origin) != ExecutionMode::Planning {
            return Ok(None);
        }
        let scope = {
            let modes = self.modes.lock().map_err(|_: PoisonError<_>| PermissionError::Poisoned)?;
            deciding_scope(&modes, origin).unwrap_or(ExecutionScope::Project(origin.project_id))
        };
        let previous = self
            .before_planning
            .lock()
            .map_err(|_: PoisonError<_>| PermissionError::Poisoned)?
            .get(&scope)
            .copied()
            .unwrap_or_default();
        self.set_mode(app, scope.into(), previous)?;
        Ok(Some(previous))
    }

    pub fn forget_room(&self, room_id: &str) {
        let scope = ExecutionScope::Room(room_id.to_string());
        if let Ok(mut modes) = self.modes.lock() {
            modes.remove(&scope);
        }
        if let Ok(mut before) = self.before_planning.lock() {
            before.remove(&scope);
        }
    }

    fn allow_pending(
        &self,
        scope: &ExecutionScope,
        approves: impl Fn(&PendingPermission) -> bool,
    ) -> Result<(), PermissionError> {
        let modes = self.modes.lock().map_err(|_: PoisonError<_>| PermissionError::Poisoned)?;
        let mut pending = self.pending.lock().map_err(|_: PoisonError<_>| PermissionError::Poisoned)?;
        let ids: Vec<String> = pending
            .iter()
            .filter(|(_, entry)| deciding_scope(&modes, &entry.origin).as_ref() == Some(scope) && approves(entry))
            .map(|(id, _)| id.clone())
            .collect();
        for id in ids {
            if let Some(entry) = pending.remove(&id) {
                // Receptor que já sumiu (tempo esgotado): nada a aprovar.
                let _ = entry.sender.send(Answer::Allow { always: false, root: false });
            }
        }
        Ok(())
    }

    fn forget(&self, id: &str) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(id);
        }
    }
}

fn deciding_scope(modes: &HashMap<ExecutionScope, ExecutionMode>, origin: &ExecutionOrigin) -> Option<ExecutionScope> {
    origin.scopes().into_iter().find(|scope| modes.contains_key(scope))
}

// Padrão salvo do projeto e, sem ele, o global; vale antes de a interface carregar o projeto.
fn stored_mode(app: &AppHandle, project_id: i64) -> ExecutionMode {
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

fn answer_outcome(answer: &Answer) -> PermissionOutcome {
    match answer {
        Answer::Allow { .. } => PermissionOutcome::Allowed,
        Answer::Deny { .. } | Answer::Closed => PermissionOutcome::Denied,
    }
}

fn verdict_of(answer: Option<Answer>) -> PermissionVerdict {
    match answer {
        Some(Answer::Allow { .. }) => PermissionVerdict::Allow,
        Some(Answer::Deny { reason }) => PermissionVerdict::Deny(reason),
        Some(Answer::Closed) | None => PermissionVerdict::Deny(None),
    }
}

fn record_answer(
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
fn rule_allows(app: &AppHandle, project_id: i64, tool: &str, target: &str) -> bool {
    if project_id <= 0 {
        return false;
    }
    let db_state = app.state::<DbState>();
    // Falha ao ler a regra não aprova: o pedido segue para o usuário.
    db_state
        .db()
        .is_some_and(|db| db.has_permission_rule(project_id, tool, target).unwrap_or(false))
}

// Pasta do projeto, usada para saber se o pedido fica dentro dela. Falha de leitura vira None (pergunta).
fn project_root(app: &AppHandle, project_id: i64) -> Option<String> {
    let db_state = app.state::<DbState>();
    db_state
        .db()
        .and_then(|db| db.project(project_id).ok())
        .map(|project| project.path)
}

// Os agentes com card trabalham em worktrees dentro dos dados do app, fora da pasta do projeto. Sem a pasta, não há escopo.
fn worktrees_root(app: &AppHandle, project_id: i64) -> Option<String> {
    let data_dir = app.path().app_data_dir().ok()?;
    Some(project_worktrees_dir(&data_dir, project_id).to_string_lossy().into_owned())
}

// Pastas que o usuário já liberou no cadastro do agente.
fn agent_extra_dirs(app: &AppHandle, agent: &Agent) -> Vec<String> {
    app.try_state::<AgentRegistry>()
        .and_then(|registry| registry.team().ok())
        .and_then(|team| team.profile(&base_agent(agent)).map(|profile| profile.extra_dirs.clone()))
        .unwrap_or_default()
}

// Pastas de artefatos/protótipos do projeto, capturas das inspeções e pasta temporária do Vokia.
fn prototype_always_roots(app: &AppHandle, project_id: i64, project_dir: Option<&str>) -> Vec<String> {
    let mut roots = Vec::new();
    if let Ok(data_dir) = app.path().app_data_dir() {
        if project_id > 0 {
            roots.push(
                data_dir
                    .join("artifacts")
                    .join(project_id.to_string())
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        roots.push(data_dir.join("temp").to_string_lossy().into_owned());
    }
    roots.extend(inspections_dir(app).map(|dir| dir.to_string_lossy().into_owned()));
    if let Some(project) = project_dir {
        roots.push(
            std::path::Path::new(project)
                .join("prototypes")
                .to_string_lossy()
                .into_owned(),
        );
    }
    roots
}

fn prototype_temp_roots() -> Vec<String> {
    vec![std::env::temp_dir().to_string_lossy().into_owned()]
}

// Detecta se a thread do card atual é vinculada a um artefato de protótipo (`artifact://...` ou `item_artifacts`).
fn is_prototype_thread(app: &AppHandle, project_id: i64, item_id: Option<&str>) -> bool {
    let Some(item_id) = item_id.filter(|id| !id.trim().is_empty()) else {
        return false;
    };
    if project_id <= 0 {
        return false;
    }
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return false;
    };
    if db
        .item_artifacts(project_id, item_id, None)
        .is_ok_and(|list| list.iter().any(|art| art.kind == crate::db::KIND_PROTOTYPE))
    {
        return true;
    }
    let Ok(snapshot) = db.list_backlog(project_id) else {
        return false;
    };
    let Some(item) = snapshot.items.into_iter().find(|it| it.id == item_id) else {
        return false;
    };
    let mut doc_ids: Vec<String> = item
        .links
        .iter()
        .filter_map(|link| link.url.as_deref()?.strip_prefix("artifact://"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if let Some(description) = item.description.as_deref() {
        for part in description.split("artifact://").skip(1) {
            let id: String = part
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if !id.is_empty() && !doc_ids.contains(&id) {
                doc_ids.push(id);
            }
        }
    }
    doc_ids.iter().any(|doc_id| {
        matches!(
            db.get_artifact(project_id, doc_id),
            Ok(crate::db::ArtifactDetail::Document(doc)) if doc.kind == crate::db::KIND_PROTOTYPE
        )
    })
}

// Só o que o usuário costuma aceitar e não recusou na janela recente recebe a sugestão.
fn suggests_always(history: &ApprovalHistory, now: u64) -> bool {
    history.approved >= ALWAYS_SUGGESTION_MIN_APPROVALS
        && history
            .last_denied_at
            .is_none_or(|denied| now.saturating_sub(denied) >= DENIAL_SUGGESTION_WINDOW_MS)
}

// Na thread quem mostra a espera é o próprio pedido: ninguém devolveria o agente a "livre" no projeto.
fn emit_agent_state(app: &AppHandle, agent: &Agent, state: AgentState, origin: &ExecutionOrigin) {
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
fn root_of(request: &PermissionRequest) -> Option<String> {
    request.input.get(COMMAND_FIELD)?;
    root_command(&target_of(request)).map(str::to_string)
}

fn root_grant_key(request: &PermissionRequest) -> Option<String> {
    root_of(request).map(|root| format!("{ROOT_GRANT_PREFIX}{}{APPROVAL_SEPARATOR}{root}", request.tool))
}

fn approval_key(request: &PermissionRequest) -> String {
    format!("{}{APPROVAL_SEPARATOR}{}", request.tool, detail(request))
}

// Espaços e quebras de linha não mudam o pedido: a contagem e a regra usam a forma colapsada.
fn target_of(request: &PermissionRequest) -> String {
    detail(request).split_whitespace().collect::<Vec<_>>().join(" ")
}

fn detail(request: &PermissionRequest) -> String {
    [COMMAND_FIELD, PATH_FIELD]
        .iter()
        .find_map(|field| request.input.get(field).and_then(|value| value.as_str()))
        .map_or_else(|| request.input.to_string(), str::to_string)
}

#[cfg(test)]
#[path = "../../tests/permission_broker_tests.rs"]
mod tests;
