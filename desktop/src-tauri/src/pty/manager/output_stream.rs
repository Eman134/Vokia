use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::session::{replay_safe_start, MAX_REPLAY_BYTES};

// Um quadro a 60 Hz: agrupar mais rápido que isso só gera mensagens que a tela não chega a mostrar.
const VISIBLE_FLUSH_INTERVAL: Duration = Duration::from_millis(16);
const HIDDEN_FLUSH_INTERVAL: Duration = Duration::from_millis(250);
const MAX_PENDING_BYTES: usize = 256 * 1024;
// Acima disso o xterm acumula mais do que consegue desenhar e o teclado começa a atrasar.
const VISIBLE_UNACKED_LIMIT: usize = 256 * 1024;
// O WebView oculto roda os timers a 1 Hz e confirma devagar: a folga maior não segura um agente que ninguém está vendo.
const HIDDEN_UNACKED_LIMIT: usize = 4 * 1024 * 1024;
const ACK_STALL_LIMIT: Duration = Duration::from_secs(5);

/// Entrega um lote à tela; `false` quando ela não existe mais.
pub(super) type OutputSink = Box<dyn Fn(Vec<u8>) -> bool + Send>;

struct Subscriber {
    window: String,
    channel_id: u32,
    sink: OutputSink,
    visible: bool,
    unacked: usize,
    // Parou de confirmar: recebe sem contrapressão até voltar, para nunca travar o terminal.
    stalled: bool,
}

impl Subscriber {
    fn is_congested(&self) -> bool {
        let limit = if self.visible { VISIBLE_UNACKED_LIMIT } else { HIDDEN_UNACKED_LIMIT };
        !self.stalled && self.unacked >= limit
    }

    fn deliver(&mut self, bytes: &[u8]) -> bool {
        self.unacked += bytes.len();
        (self.sink)(bytes.to_vec())
    }
}

#[derive(Default)]
struct StreamState {
    replay: VecDeque<u8>,
    pending: Vec<u8>,
    subscribers: Vec<Subscriber>,
}

impl StreamState {
    fn remember(&mut self, chunk: &[u8]) {
        let kept = &chunk[chunk.len().saturating_sub(MAX_REPLAY_BYTES)..];
        let overflow = (self.replay.len() + kept.len()).saturating_sub(MAX_REPLAY_BYTES);
        self.replay.drain(..overflow);
        self.replay.extend(kept);
    }

    fn replay_bytes(&self) -> Vec<u8> {
        let bytes: Vec<u8> = self.replay.iter().copied().collect();
        let start = replay_safe_start(&bytes);
        bytes[start..].to_vec()
    }

    fn is_congested(&self) -> bool {
        self.subscribers.iter().any(Subscriber::is_congested)
    }

    fn flush(&mut self) {
        if self.pending.is_empty() {
            return;
        }
        let batch = std::mem::take(&mut self.pending);
        self.subscribers.retain_mut(|subscriber| subscriber.deliver(&batch));
    }

    fn flush_interval(&self) -> Duration {
        if self.subscribers.iter().any(|subscriber| subscriber.visible) {
            VISIBLE_FLUSH_INTERVAL
        } else {
            HIDDEN_FLUSH_INTERVAL
        }
    }

    fn subscriber(&mut self, channel_id: u32) -> Option<&mut Subscriber> {
        self.subscribers.iter_mut().find(|subscriber| subscriber.channel_id == channel_id)
    }
}

/// Saída de um terminal: guarda o fim para quem chega depois e entrega o resto em lotes às telas inscritas.
/// A leitura do processo para quando as telas não acompanham (`push` bloqueia).
#[derive(Default)]
pub(super) struct OutputStream {
    state: Mutex<StreamState>,
    changed: Condvar,
}

impl OutputStream {
    fn lock(&self) -> MutexGuard<'_, StreamState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn replay(&self) -> Vec<u8> {
        self.lock().replay_bytes()
    }

    /// Inscreve a tela, que recebe primeiro o replay. Cada janela tem um painel por terminal: inscrever de novo troca.
    pub(super) fn attach(&self, window: &str, channel_id: u32, visible: bool, sink: OutputSink) {
        let mut state = self.lock();
        // O que está pendente já faz parte do replay: sai antes para a nova tela não receber duas vezes.
        state.flush();
        state.subscribers.retain(|subscriber| subscriber.window != window);
        let mut subscriber = Subscriber {
            window: window.to_string(),
            channel_id,
            sink,
            visible,
            unacked: 0,
            stalled: false,
        };
        let replay = state.replay_bytes();
        if replay.is_empty() || subscriber.deliver(&replay) {
            state.subscribers.push(subscriber);
        }
        self.changed.notify_all();
    }

    pub(super) fn detach(&self, channel_id: u32) {
        self.lock().subscribers.retain(|subscriber| subscriber.channel_id != channel_id);
        self.changed.notify_all();
    }

    pub(super) fn set_visible(&self, channel_id: u32, visible: bool) {
        if let Some(subscriber) = self.lock().subscriber(channel_id) {
            subscriber.visible = visible;
        }
        self.changed.notify_all();
    }

    pub(super) fn ack(&self, channel_id: u32, bytes: usize) {
        if let Some(subscriber) = self.lock().subscriber(channel_id) {
            subscriber.unacked = subscriber.unacked.saturating_sub(bytes);
            subscriber.stalled = false;
        }
        self.changed.notify_all();
    }

    pub(super) fn push(&self, chunk: &[u8]) {
        let mut state = self.lock();
        while state.pending.len() >= MAX_PENDING_BYTES {
            state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
        state.remember(chunk);
        state.pending.extend_from_slice(chunk);
        self.changed.notify_all();
    }

    pub(super) fn finish(&self, finished: &AtomicBool) {
        // Sob o lock: o aviso não se perde entre a checagem e a espera de `deliver_until`.
        let _state = self.lock();
        finished.store(true, Ordering::SeqCst);
        self.changed.notify_all();
    }

    /// Entrega lotes até `finish`. O primeiro lote depois de um silêncio sai na hora; os seguintes esperam o intervalo.
    pub(super) fn deliver_until(&self, finished: &AtomicBool) {
        loop {
            let mut state = self.lock();
            while state.pending.is_empty() {
                if finished.load(Ordering::SeqCst) {
                    return;
                }
                state = self.changed.wait(state).unwrap_or_else(PoisonError::into_inner);
            }
            state = self.wait_for_room(state);
            state.flush();
            let interval = state.flush_interval();
            drop(state);
            self.changed.notify_all();
            if !finished.load(Ordering::SeqCst) {
                std::thread::sleep(interval);
            }
        }
    }

    fn wait_for_room<'a>(&'a self, mut state: MutexGuard<'a, StreamState>) -> MutexGuard<'a, StreamState> {
        let deadline = Instant::now() + ACK_STALL_LIMIT;
        while state.is_congested() {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                for subscriber in state.subscribers.iter_mut().filter(|subscriber| subscriber.is_congested()) {
                    subscriber.stalled = true;
                }
                break;
            };
            state = self
                .changed
                .wait_timeout(state, remaining)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        state
    }
}

#[cfg(test)]
#[path = "output_stream_tests.rs"]
mod tests;
