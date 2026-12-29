use std::collections::{HashMap, HashSet};
use std::fmt;
use std::sync::{Mutex, PoisonError};

use tauri::{AppHandle, Emitter, Manager};
use tokio::sync::oneshot;
use tokio::time::timeout;

use crate::claude::{PermissionRequest, PermissionVerdict};
use crate::db::{anchored_channel, DbState, PermissionResult};
use crate::events::{Agent, AgentState, PermissionOutcome, VokiaEvent, EVENT_NAME};
use crate::orchestrator::now_millis;

use super::abandoned::AbandonedRequest;
pub use super::gate::PermissionGate;
use super::mode::ExecutionMode;
pub(super) use super::rules::{emit_agent_state, COMMAND_FIELD, PATH_FIELD};
use super::rules::{
    answer_outcome, deciding_scope, detail, record_answer, root_of, stored_mode, suggests_always,
    target_of, verdict_of,
};
use super::scope::{ExecutionOrigin, ExecutionScope};

pub use crate::tool_limits::PERMISSION_WAIT_LIMIT;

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

impl PermissionBroker {
    // Sem resposta no limite ou com falha ao avisar a tela, o resultado é negar.
    pub(super) async fn request(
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
        if self.register(&request.id, entry).is_err() {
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
        let abandoned = AbandonedRequest { broker: self, app, id: &request.id, agent: &agent, origin: &origin };
        let (outcome, answer) = match timeout(PERMISSION_WAIT_LIMIT, receiver).await {
            Ok(Ok(answer)) => (answer_outcome(&answer), Some(answer)),
            Ok(Err(_)) => (PermissionOutcome::Denied, None),
            Err(_) => (PermissionOutcome::Expired, None),
        };
        std::mem::forget(abandoned);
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

    fn register(&self, id: &str, entry: PendingPermission) -> Result<(), PermissionError> {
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

    // Remove o override de escopo específico (tela/card/canal) para voltar a herdar do escopo pai/projeto.
    pub fn clear_mode(&self, origin: ExecutionOrigin) -> Result<(), PermissionError> {
        let scope = origin.scope();
        self.before_planning
            .lock()
            .map_err(|_: PoisonError<_>| PermissionError::Poisoned)?
            .remove(&scope);
        self.modes
            .lock()
            .map_err(|_: PoisonError<_>| PermissionError::Poisoned)?
            .remove(&scope);
        Ok(())
    }

    // O modo vale só para o escopo mais específico da origem. Bypass resolve como permitidos os pendentes que ele
    // governa e auto só os que aprovaria sozinho; sair do modo não mexe neles.
    pub fn set_mode(
        &self,
        app: &AppHandle,
        origin: ExecutionOrigin,
        mode: ExecutionMode,
    ) -> Result<(), PermissionError> {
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
    pub fn leave_planning(
        &self,
        app: &AppHandle,
        origin: &ExecutionOrigin,
    ) -> Result<Option<ExecutionMode>, PermissionError> {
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

    pub(super) fn forget(&self, id: &str) {
        if let Ok(mut pending) = self.pending.lock() {
            pending.remove(id);
        }
    }
}

#[cfg(test)]
#[path = "../../tests/permission_broker_tests.rs"]
mod tests;
