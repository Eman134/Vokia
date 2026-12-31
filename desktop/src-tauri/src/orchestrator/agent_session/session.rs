use std::collections::HashSet;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use crate::claude::{Access, ClaudeError, LiveSession, ProjectAccess, Reply};
use crate::permissions::PermissionGate;
use crate::steering::SteerInbox;

use super::call::AgentCall;
use super::mcp_launch::{open_mcp, send_in_slot_with_steer};
use super::session_store::{Attempt, Place, SessionStore};
use super::super::console::ConsoleSink;
use super::super::error::FlowError;
use super::super::prompts::StepPrompts;
use super::super::session_policy::{
    ContextLoad, SESSION_CLOSE_TIMEOUT_SECS,
    SESSION_IDLE_LIMIT_SECS, SESSION_RECOVERY_LIMIT,
};
use super::super::session_pool::NO_PID;

pub(in crate::orchestrator) const SESSION_CLOSE_GRACE: Duration = Duration::from_secs(SESSION_CLOSE_TIMEOUT_SECS);
pub(in crate::orchestrator) const SESSION_IDLE_LIMIT: Duration = Duration::from_secs(SESSION_IDLE_LIMIT_SECS);

#[derive(Default)]
pub(in crate::orchestrator) struct AgentSession {
    pub(in crate::orchestrator) live: Option<LiveSession>,
    pub(in crate::orchestrator) session_id: Option<String>,
    pub(in crate::orchestrator) messages: u32,
    pub(in crate::orchestrator) context: ContextLoad,
    pub(in crate::orchestrator) compact_percent: Option<u8>,
    pub(in crate::orchestrator) economic: bool,
    pub(in crate::orchestrator) recoveries: u32,
    pub(in crate::orchestrator) fresh_only: bool,
    pub(in crate::orchestrator) last_used: Option<Instant>,
    pub(in crate::orchestrator) granted: Arc<StdMutex<HashSet<String>>>,
    pub(in crate::orchestrator) pid: Arc<AtomicU32>,
    pub(in crate::orchestrator) stops: Arc<AtomicU64>,
    pub(in crate::orchestrator) place: Option<Place>,
    pub(in crate::orchestrator) provider_key: Option<(String, String)>,
    pub(in crate::orchestrator) preloaded_at: Option<Instant>,
}

impl AgentSession {
    // A degradação e as falhas contam por mensagem; a sessão, ao contrário do pool antigo, atravessa várias.
    pub(in crate::orchestrator) fn begin_exchange(&mut self) {
        self.recoveries = 0;
        self.fresh_only = false;
    }

    pub(in crate::orchestrator) fn rotation_due(&self) -> bool {
        super::super::session_policy::rotation_due_for_economy(
            self.messages,
            &self.context,
            self.compact_percent,
            self.economic,
        )
    }

    pub(in crate::orchestrator) fn forget_grants(&self) {
        if let Ok(mut granted) = self.granted.lock() {
            granted.clear();
        }
    }

    // Fecha só o processo: o session_id fica para o próximo --resume.
    pub(in crate::orchestrator) async fn end(&mut self) {
        self.close_live().await;
        self.forget_grants();
    }

    #[allow(clippy::too_many_arguments)]
    pub(in crate::orchestrator) async fn reply(
        &mut self,
        project: ProjectAccess<'_>,
        gate: PermissionGate<'_>,
        store: &SessionStore<'_>,
        call: &AgentCall,
        prompts: &StepPrompts,
        first: bool,
        console: &ConsoleSink<'_>,
        mut inbox: Option<&mut SteerInbox>,
    ) -> Result<Option<Reply>, FlowError> {
        let place = Place::of(project, call);
        let provider_key = (call.adapter.config().id.clone(), call.model.clone());
        let stop_epoch = self.stops.load(Ordering::SeqCst);
        let mut next = self.first_attempt(store, &place, &provider_key).await?;
        while let Some(attempt) = next {
            let was_unused_preload = self.is_unused_preload();
            match self
                .attempt(
                    project,
                    gate.clone(),
                    call,
                    attempt,
                    prompts,
                    first,
                    console,
                    inbox.as_deref_mut(),
                )
                .await
            {
                Ok(reply) => {
                    if let Some(session_id) = &self.session_id {
                        store.save(session_id)?;
                    }
                    return Ok(Some(reply));
                }
                // Morte no meio da resposta de um processo já em uso: reenviar poderia repetir um comando; o erro vai ao feed.
                Err(error)
                    if error.is_session_loss()
                        && self.stops.load(Ordering::SeqCst) == stop_epoch
                        && (attempt != Attempt::Reuse || was_unused_preload) =>
                {
                    if attempt == Attempt::Resume || was_unused_preload {
                        self.session_id = None;
                        store.clear()?;
                    }
                    next = self.after_loss(attempt);
                }
                Err(error) => return Err(error.into()),
            }
        }
        Ok(None)
    }

    // A conversa do card que sai fica guardada e a do card que entra, se a instância já a teve, é retomada:
    // alternar entre cards na mesma instância não apaga o contexto de nenhum deles.
    fn switch_card(&mut self, store: &SessionStore<'_>, from: Option<&str>, to: Option<&str>) -> Result<(), FlowError> {
        if let (Some(from), Some(session_id)) = (from, self.session_id.take()) {
            store.stash(from, &session_id)?;
        }
        store.clear()?;
        self.session_id = match to {
            Some(item) => store.take_stashed(item)?,
            None => None,
        };
        if let Some(session_id) = &self.session_id {
            store.save(session_id)?;
        }
        Ok(())
    }

    pub(super) async fn first_attempt(
        &mut self,
        store: &SessionStore<'_>,
        place: &Place,
        provider_key: &(String, String),
    ) -> Result<Option<Attempt>, FlowError> {
        // Sessão aberta em outro diretório, com outro acesso ou de outro item não atende este pedido; o --resume só vale para o mesmo item.
        if let Some(known) = self.place.replace(place.clone()) {
            if known != *place {
                self.close_live().await;
                if known.item_id != place.item_id {
                    self.switch_card(store, known.item_id.as_deref(), place.item_id.as_deref())?;
                }
            }
        }
        if self
            .provider_key
            .as_ref()
            .is_some_and(|known| known != provider_key)
        {
            self.close_live().await;
        }
        if self.live.is_none() {
            if self.rotation_due() {
                self.session_id = None;
                store.clear()?;
            }
            if self.session_id.is_none() {
                self.session_id = store.load()?.filter(|id| !id.contains(':'));
            }
            let attempt = if self.session_id.is_some() {
                Attempt::Resume
            } else {
                Attempt::Open
            };
            return Ok(Some(attempt));
        }
        if self.rotation_due() {
            self.close_live().await;
            self.session_id = None;
            return Ok(Some(Attempt::Open));
        }
        if self
            .last_used
            .is_some_and(|used| used.elapsed() >= SESSION_IDLE_LIMIT)
        {
            self.close_live().await;
            return Ok(self.after_loss(Attempt::Reuse));
        }
        Ok(Some(Attempt::Reuse))
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) async fn attempt(
        &mut self,
        project: ProjectAccess<'_>,
        gate: PermissionGate<'_>,
        call: &AgentCall,
        attempt: Attempt,
        prompts: &StepPrompts,
        _first: bool,
        console: &ConsoleSink<'_>,
        inbox: Option<&mut SteerInbox>,
    ) -> Result<Reply, ClaudeError> {
        let is_fresh_preload = attempt == Attempt::Reuse
            && self.is_unused_preload()
            && self.session_id.is_none();
        let message = match attempt {
            Attempt::Open => &prompts.opening,
            Attempt::Reuse if is_fresh_preload => &prompts.opening,
            Attempt::Reuse | Attempt::Resume => &prompts.follow_up,
            Attempt::Minimal => &prompts.minimal,
        };
        let mut live = match (attempt, self.live.take()) {
            (Attempt::Reuse, Some(live)) => live,
            (_, previous) => {
                if let Some(previous) = previous {
                    previous.close(SESSION_CLOSE_GRACE).await;
                    self.pid.store(NO_PID, Ordering::SeqCst);
                }
                let resume = match attempt {
                    Attempt::Resume => self.session_id.as_deref(),
                    _ => None,
                };
                LiveSession::open(
                    &call.program,
                    &call.user_args,
                    &call.role,
                    &call.model,
                    Access::Project(project),
                    resume,
                    open_mcp(call)?,
                )?
            }
        };
        self.pid
            .store(live.pid().unwrap_or(NO_PID), Ordering::SeqCst);
        match send_in_slot_with_steer(&mut live, call, message, inbox, &gate, console).await {
            Ok(reply) => {
                self.session_id = live.session_id().map(str::to_string);
                self.live = Some(live);
                self.messages = match attempt {
                    Attempt::Open | Attempt::Minimal => 1,
                    Attempt::Reuse | Attempt::Resume => self.messages + 1,
                };
                self.context = reply
                    .usage
                    .as_ref()
                    .map(ContextLoad::from_usage)
                    .unwrap_or_default();
                self.last_used = Some(Instant::now());
                self.preloaded_at = None;
                self.provider_key = Some((call.adapter.config().id.clone(), call.model.clone()));
                Ok(reply)
            }
            Err(error) => {
                live.close(SESSION_CLOSE_GRACE).await;
                self.pid.store(NO_PID, Ordering::SeqCst);
                self.provider_key = None;
                Err(error)
            }
        }
    }

    pub(super) fn after_loss(&mut self, failed: Attempt) -> Option<Attempt> {
        if failed == Attempt::Resume {
            return Some(Attempt::Minimal);
        }
        self.recoveries += 1;
        if self.recoveries >= SESSION_RECOVERY_LIMIT {
            self.fresh_only = true;
            return None;
        }
        match failed {
            Attempt::Minimal => {
                self.fresh_only = true;
                None
            }
            _ if self.session_id.is_some() => Some(Attempt::Resume),
            _ => Some(Attempt::Minimal),
        }
    }

    pub(in crate::orchestrator) async fn degrade(&mut self) {
        self.fresh_only = true;
        self.close_live().await;
    }

    pub(in crate::orchestrator) async fn close_live(&mut self) {
        if let Some(live) = self.live.take() {
            live.close(SESSION_CLOSE_GRACE).await;
            self.pid.store(NO_PID, Ordering::SeqCst);
            self.provider_key = None;
            self.preloaded_at = None;
        }
    }

    pub(in crate::orchestrator) fn adopt_preload(
        &mut self,
        live: LiveSession,
        session_id: Option<String>,
        place: Place,
        provider_key: (String, String),
    ) {
        self.pid
            .store(live.pid().unwrap_or(NO_PID), Ordering::SeqCst);
        self.live = Some(live);
        self.session_id = session_id;
        self.messages = 0;
        self.last_used = None;
        self.preloaded_at = Some(Instant::now());
        self.place = Some(place);
        self.provider_key = Some(provider_key);
    }

    pub(in crate::orchestrator) fn is_unused_preload(&self) -> bool {
        self.live.is_some() && self.last_used.is_none()
    }

    // Processo vivo que já conversou sobre o mesmo assunto. O pré-carregado ainda não ouviu nada, e o de outro card é
    // fechado ao receber este pedido: os dois respondem com uma sessão nova.
    pub(in crate::orchestrator) fn continues_conversation_of(&self, item_id: Option<&str>) -> bool {
        self.live.is_some()
            && !self.is_unused_preload()
            && self.place.as_ref().is_some_and(|place| place.item_id.as_deref() == item_id)
    }

    // A sessão usada conta desde a última resposta; a pré-carregada, desde a abertura.
    pub(in crate::orchestrator) fn is_idle(&self, limit: Duration) -> bool {
        self.live.is_some()
            && self
                .last_used
                .or(self.preloaded_at)
                .is_some_and(|since| since.elapsed() >= limit)
    }
}
