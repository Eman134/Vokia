// Instâncias que estão no meio de um turno, em threads, cards e canais; quem aceita mensagem a recebe sem esperar o fim.
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::mpsc;

use crate::agents::{is_agent_or_replica, Agent};
use crate::db::anchored_channel;
use crate::steering::{Steer, SteerInbox};

use super::console::RoomSpeaker;
use super::turn_segment::{SegmentStage, TurnSegment};

#[derive(Clone)]
pub(crate) struct SteerTarget {
    pub(crate) segment: TurnSegment,
    sender: mpsc::UnboundedSender<Steer>,
}

impl SteerTarget {
    pub(crate) fn send(&self, prompt: String, request: &str) -> bool {
        self.sender.send(Steer { prompt, request: request.to_string() }).is_ok()
    }

    // O provedor sem entrega no meio do turno descarta a caixa de entrada logo ao registrar.
    fn takes_messages(&self) -> bool {
        !self.sender.is_closed()
    }
}

struct ActiveSteer {
    id: u64,
    target: SteerTarget,
}

// Um por app: o turno de um nunca recebe a mensagem de outro.
#[derive(Clone, Default)]
pub struct SteerRegistry {
    active: Arc<Mutex<Vec<ActiveSteer>>>,
    next_id: Arc<AtomicU64>,
    // App fechando: turno que ainda comece (a continuação de um que o encerramento matou) não grava nem publica trecho.
    closing: Arc<AtomicBool>,
}

// Mantém a instância visível para o envio imediato enquanto o turno estiver ativo.
pub(crate) struct SteerGuard {
    registry: SteerRegistry,
    id: u64,
}

impl Drop for SteerGuard {
    fn drop(&mut self) {
        self.registry.lock().retain(|entry| entry.id != self.id);
    }
}

impl SteerRegistry {
    fn lock(&self) -> MutexGuard<'_, Vec<ActiveSteer>> {
        self.active.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn register(&self, segment: &TurnSegment) -> (SteerGuard, SteerInbox) {
        let (sender, inbox) = SteerInbox::channel();
        let id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut active = self.lock();
        if self.closing.load(Ordering::SeqCst) {
            segment.freeze_progress();
        }
        active.push(ActiveSteer { id, target: SteerTarget { segment: segment.clone(), sender } });
        (SteerGuard { registry: self.clone(), id }, inbox)
    }

    // A instância que começou por último, entre as que `matches` aceita.
    fn latest<T>(&self, mut matches: impl FnMut(&SteerTarget) -> Option<T>) -> Option<(SteerTarget, T)> {
        self.lock()
            .iter()
            .rev()
            .find_map(|entry| matches(&entry.target).map(|found| (entry.target.clone(), found)))
    }

    /// Instância rodando na thread. Com `target_agent_id` (menção explícita), só essa instância específica serve.
    pub(crate) fn room_target(&self, room_id: &str, target_agent_id: Option<&str>) -> Option<(SteerTarget, RoomSpeaker)> {
        self.latest(|target| match target.segment.stage() {
            SegmentStage::Room { speaker, .. }
                if target.takes_messages()
                    && speaker.room_id == room_id
                    && target_agent_id.is_none_or(|id| speaker.agent_id.eq_ignore_ascii_case(id)) =>
            {
                Some(speaker.clone())
            }
            _ => None,
        })
    }

    /// Instância do destinatário (ele ou uma réplica) que pode receber a mensagem no turno em andamento nesta conversa.
    pub(crate) fn team_target(
        &self,
        project_id: i64,
        recipient: &Agent,
        item_id: Option<&str>,
        channel_id: Option<i64>,
    ) -> Option<(SteerTarget, Agent)> {
        self.latest(|target| {
            target.takes_messages().then(|| turn_of(target, project_id, recipient, item_id, channel_id)).flatten()
        })
    }

    /// Como `team_target`, mas vale também o turno que não aceita mensagem no meio: a conversa está ocupada.
    pub(crate) fn team_turn(
        &self,
        project_id: i64,
        recipient: &Agent,
        item_id: Option<&str>,
        channel_id: Option<i64>,
    ) -> Option<Agent> {
        self.latest(|target| turn_of(target, project_id, recipient, item_id, channel_id)).map(|(_, agent)| agent)
    }

    // Encerrar o app mata os turnos: sem congelar antes, o erro deles apagaria o que foi guardado.
    pub(super) fn freeze_progress(&self) {
        let active = self.lock();
        self.closing.store(true, Ordering::SeqCst);
        for entry in active.iter() {
            entry.target.segment.freeze_progress();
        }
    }

    /// Trechos no ar de uma instância, em cards e canais.
    pub(crate) fn team_segments(&self, project_id: i64, agent: &Agent) -> Vec<TurnSegment> {
        self.lock()
            .iter()
            .map(|entry| &entry.target.segment)
            .filter(|segment| {
                matches!(segment.stage(), SegmentStage::Team { key, .. } if key.project_id == project_id && key.agent == *agent)
            })
            .cloned()
            .collect()
    }
}

fn turn_of(
    target: &SteerTarget,
    project_id: i64,
    recipient: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> Option<Agent> {
    match target.segment.stage() {
        SegmentStage::Team { key, item_id: running_item, channel_id: running_channel }
            if key.project_id == project_id
                && is_agent_or_replica(key.agent.as_str(), recipient)
                && same_conversation(running_item.as_deref(), *running_channel, item_id, channel_id) =>
        {
            Some(key.agent.clone())
        }
        _ => None,
    }
}

// O mesmo card ou, sem card, o mesmo canal.
pub(super) fn same_conversation(
    running_item: Option<&str>,
    running_channel: Option<i64>,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> bool {
    running_item == item_id
        && (item_id.is_some() || anchored_channel(running_channel, None) == anchored_channel(channel_id, None))
}
