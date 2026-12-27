use std::collections::HashSet;
use std::sync::{Arc, Mutex as StdMutex, MutexGuard, PoisonError};

use tauri::{AppHandle, Emitter};

use crate::claude::{ToolStatus, TurnActivity};
use crate::commands::ephemeral::EPHEMERAL_ACTIVITY_EVENT;
use crate::db::EphemeralProgress;

use super::console::{EphemeralActivityEvent, RoomSpeaker};
use super::ephemeral_progress::ProgressRecorder;

const REPLY_OPEN: &str = "<user_reply>";
const REPLY_CLOSE: &str = "</user_reply>";
const BLOCK_SEPARATOR: &str = "\n\n";

// Resposta do agente a uma mensagem recebida no meio do turno, separada do resto do texto.
pub(super) fn extract_user_reply(raw: &str) -> (Option<String>, String) {
    let Some(start) = raw.rfind(REPLY_OPEN) else {
        return (None, raw.to_string());
    };
    let body = start + REPLY_OPEN.len();
    let Some(length) = raw[body..].find(REPLY_CLOSE) else {
        return (None, raw.to_string());
    };
    let reply = raw[body..body + length].trim();
    let before = raw[..start].trim();
    let after = raw[body + length + REPLY_CLOSE.len()..].trim();
    let rest = [before, after].into_iter().filter(|part| !part.is_empty()).collect::<Vec<_>>().join(BLOCK_SEPARATOR);
    ((!reply.is_empty()).then(|| reply.to_string()), rest)
}

// O Codex devolve no fim o texto do turno inteiro; compara sem os espaços porque ele separa os blocos de outro jeito.
fn after_posted<'t>(text: &'t str, posted: &str) -> &'t str {
    let mut rest = text.chars();
    for expected in posted.chars().filter(|c| !c.is_whitespace()) {
        if rest.by_ref().find(|c| !c.is_whitespace()) != Some(expected) {
            return text;
        }
    }
    let rest = rest.as_str().trim_start();
    if rest.is_empty() { text } else { rest }
}

// O que os trechos anteriores já levaram para a conversa; a CLI continua mandando o turno acumulado.
#[derive(Default)]
struct Posted {
    calls: HashSet<String>,
    thinking: String,
    thinking_ms: u64,
    text: String,
}

#[derive(Default)]
struct SegmentState {
    turn: TurnActivity,
    text: String,
    user_reply: Option<String>,
    posted: Posted,
}

impl SegmentState {
    fn visible(&self, turn: &TurnActivity) -> TurnActivity {
        let mut activity = turn.clone();
        activity.tools.retain(|tool| !self.posted.calls.contains(&tool.call_id));
        activity.thinking_text = activity
            .thinking_text
            .map(|text| text.strip_prefix(&self.posted.thinking).unwrap_or(&text).trim_start().to_string())
            .filter(|text| !text.is_empty());
        activity.thinking_ms = activity
            .thinking_ms
            .map(|spent| spent.saturating_sub(self.posted.thinking_ms))
            .filter(|spent| *spent > 0 || self.posted.thinking_ms == 0);
        activity.user_reply = self.user_reply.clone();
        activity
    }

    // A ferramenta que ainda roda segue no trecho novo; congelada aqui, pareceria ter terminado ou falhado.
    fn split(&mut self) -> EphemeralProgress {
        let mut activity = self.visible(&self.turn);
        activity.tools.retain(|tool| tool.status != ToolStatus::Running);
        activity.current_step_label = None;
        activity.plan = None;
        let text = std::mem::take(&mut self.text);
        self.posted.calls.extend(activity.tools.iter().map(|tool| tool.call_id.clone()));
        self.posted.thinking = self.turn.thinking_text.clone().unwrap_or_default();
        self.posted.thinking_ms = self.turn.thinking_ms.unwrap_or_default();
        self.posted.text.push_str(&text);
        self.user_reply = None;
        EphemeralProgress { text, activity }
    }
}

// Trecho do turno que está na tela: começa com o turno e recomeça a cada mensagem que o usuário manda ao agente.
#[derive(Clone)]
pub(crate) struct RoomSegment {
    app: AppHandle,
    speaker: RoomSpeaker,
    progress: Option<ProgressRecorder>,
    state: Arc<StdMutex<SegmentState>>,
}

impl RoomSegment {
    pub(super) fn new(app: &AppHandle, speaker: RoomSpeaker, progress: Option<ProgressRecorder>) -> Self {
        Self { app: app.clone(), speaker, progress, state: Arc::default() }
    }

    pub(crate) fn speaker(&self) -> &RoomSpeaker {
        &self.speaker
    }

    pub(super) fn reset(&self) {
        *self.lock() = SegmentState::default();
        if let Some(progress) = &self.progress {
            progress.reset();
        }
    }

    pub(super) fn close(&self) {
        if let Some(progress) = &self.progress {
            progress.close();
        }
    }

    pub(super) fn observe(&self, turn: TurnActivity) -> TurnActivity {
        let mut state = self.lock();
        let activity = state.visible(&turn);
        state.turn = turn;
        if let Some(progress) = &self.progress {
            progress.activity(&activity);
        }
        activity
    }

    pub(super) fn text_delta(&self, delta: &str) {
        if let Some(progress) = &self.progress {
            progress.text_delta(delta);
        }
        self.push_text("", delta);
    }

    pub(super) fn text_block(&self, block: &str) {
        if let Some(progress) = &self.progress {
            progress.text_block(block);
        }
        self.push_text(BLOCK_SEPARATOR, block.trim());
    }

    fn push_text(&self, separator: &str, text: &str) {
        let activity = {
            let mut state = self.lock();
            if !state.text.is_empty() {
                state.text.push_str(separator);
            }
            state.text.push_str(text);
            let (reply, _) = extract_user_reply(&state.text);
            if reply.is_none() || reply == state.user_reply {
                return;
            }
            state.user_reply = reply;
            state.visible(&state.turn)
        };
        if let Some(progress) = &self.progress {
            progress.activity(&activity);
        }
        self.emit(activity);
    }

    pub(super) fn emit(&self, activity: TurnActivity) {
        let _ = self
            .app
            .emit(EPHEMERAL_ACTIVITY_EVENT, EphemeralActivityEvent { speaker: self.speaker.clone(), activity });
    }

    // Congela o que foi feito até aqui e devolve para virar mensagem; o que vier depois começa outro trecho.
    pub(crate) fn split(&self) -> EphemeralProgress {
        let (recap, live) = {
            let mut state = self.lock();
            let recap = state.split();
            let live = state.visible(&state.turn);
            if let Some(progress) = &self.progress {
                progress.restart(&live);
            }
            (recap, live)
        };
        self.emit(live);
        recap
    }

    // Texto e atividade finais só com o que ainda não foi para a conversa.
    pub(super) fn finish(&self, text: &str, turn: TurnActivity) -> (String, Option<TurnActivity>) {
        let state = self.lock();
        let turn = if turn.tools.is_empty() && turn.thinking_text.is_none() { &state.turn } else { &turn };
        let mut activity = state.visible(turn);
        let (tagged, rest) = extract_user_reply(after_posted(text, &state.posted.text));
        let reply = tagged.or(activity.user_reply.take());
        let text = match reply {
            // O turno acabou na própria resposta: ela é a mensagem, sem destaque repetido.
            Some(reply) if rest.trim().is_empty() => reply,
            reply => {
                activity.user_reply = reply;
                rest
            }
        };
        (text, (!activity.is_blank()).then_some(activity))
    }

    fn lock(&self) -> MutexGuard<'_, SegmentState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
