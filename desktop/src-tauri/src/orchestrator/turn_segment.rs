use std::collections::HashSet;
use std::sync::{Arc, Mutex as StdMutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter};

use crate::claude::{ToolStatus, TurnActivity};
use crate::commands::ephemeral::EPHEMERAL_ACTIVITY_EVENT;
use crate::db::{EphemeralProgress, SegmentPlace};
use crate::events::VokiaEvent;
use crate::session_key::SessionKey;

use super::console::{EphemeralActivityEvent, RoomSpeaker};
use super::emit::emit;
use super::progress_recorder::{ProgressRecorder, ProgressTarget};

const REPLY_OPEN: &str = "<user_reply>";
const REPLY_CLOSE: &str = "</user_reply>";
const TITLE_OPEN: &str = "<thread_title>";
const TITLE_CLOSE: &str = "</thread_title>";
const BLOCK_SEPARATOR: &str = "\n\n";
const LIVE_TEXT_EMIT_INTERVAL: Duration = Duration::from_millis(100);

fn strip_tag_blocks(raw: &str, open: &str, close: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(start) = rest.find(open) {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + open.len()..];
        if let Some(rel_end) = after_open.find(close) {
            rest = &after_open[rel_end + close.len()..];
        } else {
            return out;
        }
    }
    if let Some(lt) = rest.rfind('<') {
        let tail = &rest[lt..];
        if open.starts_with(tail) {
            out.push_str(&rest[..lt]);
            return out;
        }
    }
    out.push_str(rest);
    out
}

// Texto visível durante o streaming: oculta tags internas (<thread_title>, <user_reply>), mesmo enquanto ainda fecham.
pub(super) fn live_partial_text(raw: &str) -> Option<String> {
    let without_title = strip_tag_blocks(raw, TITLE_OPEN, TITLE_CLOSE);
    let without_reply = strip_tag_blocks(&without_title, REPLY_OPEN, REPLY_CLOSE);
    let trimmed = without_reply.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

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
    if posted.trim().is_empty() {
        return text;
    }
    let mut rest = text.chars();
    for expected in posted.chars().filter(|c| !c.is_whitespace()) {
        if rest.by_ref().find(|c| !c.is_whitespace()) != Some(expected) {
            return text;
        }
    }
    rest.as_str().trim_start()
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
    was_split: bool,
    last_text_emit: Option<Instant>,
    had_visible_text: bool,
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
        activity.partial_text = live_partial_text(&self.text);
        activity
    }

    // Com o turno seguindo, a ferramenta que ainda roda vai para o trecho novo; congelada aqui, pareceria ter terminado
    // ou falhado. Parado, este é o último trecho e leva tudo.
    fn split(&mut self, turn_goes_on: bool) -> EphemeralProgress {
        let mut activity = self.visible(&self.turn);
        if turn_goes_on {
            activity.tools.retain(|tool| tool.status != ToolStatus::Running);
            activity.current_step_label = None;
            activity.plan = None;
        }
        activity.partial_text = None;
        let text = std::mem::take(&mut self.text);
        self.posted.calls.extend(activity.tools.iter().map(|tool| tool.call_id.clone()));
        self.posted.thinking = self.turn.thinking_text.clone().unwrap_or_default();
        self.posted.thinking_ms = self.turn.thinking_ms.unwrap_or_default();
        self.posted.text.push_str(&text);
        self.user_reply = None;
        self.was_split = true;
        self.last_text_emit = None;
        self.had_visible_text = false;
        EphemeralProgress { text, activity }
    }
}

// Onde o turno acontece: decide por onde a atividade sai e onde o trecho fechado é publicado.
pub(super) enum SegmentStage {
    // Thread avulsa.
    Room { speaker: RoomSpeaker },
    // Conversa da equipe, num card ou num canal.
    Team { key: SessionKey, item_id: Option<String>, channel_id: Option<i64> },
}

// Trecho do turno que está na tela: começa com o turno e recomeça a cada mensagem que o usuário manda ao agente.
#[derive(Clone)]
pub(crate) struct TurnSegment {
    app: AppHandle,
    stage: Arc<SegmentStage>,
    state: Arc<StdMutex<SegmentState>>,
    // O progresso vai ao banco para sobreviver a uma interrupção; turnos auxiliares não o guardam.
    progress: Option<ProgressRecorder>,
}

impl TurnSegment {
    pub(super) fn room(app: &AppHandle, speaker: RoomSpeaker, progress: Option<ProgressRecorder>) -> Self {
        Self::new(app, SegmentStage::Room { speaker }, progress)
    }

    pub(super) fn team(app: &AppHandle, key: SessionKey, item_id: Option<String>, channel_id: Option<i64>) -> Self {
        Self::new(app, SegmentStage::Team { key, item_id, channel_id }, None)
    }

    // Turno cuja resposta vai para a conversa do card ou canal.
    pub(super) fn conversation(app: &AppHandle, key: SessionKey, item_id: Option<String>, channel_id: Option<i64>) -> Self {
        let place = SegmentPlace {
            project_id: key.project_id,
            agent: key.agent.as_str().to_string(),
            item_id: item_id.clone(),
            channel_id,
        };
        let progress = ProgressRecorder::new(app, ProgressTarget::Conversation(place));
        Self::new(app, SegmentStage::Team { key, item_id, channel_id }, Some(progress))
    }

    fn new(app: &AppHandle, stage: SegmentStage, progress: Option<ProgressRecorder>) -> Self {
        Self { app: app.clone(), stage: Arc::new(stage), state: Arc::default(), progress }
    }

    pub(super) fn stage(&self) -> &SegmentStage {
        &self.stage
    }

    pub(super) fn is_room(&self) -> bool {
        matches!(*self.stage, SegmentStage::Room { .. })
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

    // O app está fechando: o que foi feito até agora fica no banco, mesmo que o turno ainda morra com erro.
    pub(crate) fn freeze_progress(&self) {
        if let Some(progress) = &self.progress {
            progress.freeze();
        }
    }

    // Só vale com o turno no ar: fechar o turno também encerra o gravador.
    pub(crate) fn is_frozen(&self) -> bool {
        self.progress.as_ref().is_some_and(ProgressRecorder::is_closed)
    }

    // Respostas a mensagens do meio do turno, contando as dos trechos que já foram para a conversa.
    pub(crate) fn reply_count(&self) -> usize {
        let state = self.lock();
        [&state.posted.text, &state.text].iter().map(|text| text.matches(REPLY_CLOSE).count()).sum()
    }

    // Depois de um corte, o fim do turno só publica o que ainda não foi para a conversa.
    pub(super) fn was_split(&self) -> bool {
        self.lock().was_split
    }

    pub(super) fn observe(&self, turn: TurnActivity) -> TurnActivity {
        let mut state = self.lock();
        let activity = state.visible(&turn);
        state.turn = turn;
        if let Some(progress) = &self.progress {
            progress.activity(&without_partial(&activity));
        }
        activity
    }

    pub(super) fn text_delta(&self, delta: &str) {
        if delta.is_empty() {
            return;
        }
        if let Some(progress) = &self.progress {
            progress.text_delta(delta);
        }
        self.push_text("", delta, false);
    }

    pub(super) fn text_block(&self, block: &str) {
        let trimmed = block.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(progress) = &self.progress {
            progress.text_block(trimmed);
        }
        self.push_text(BLOCK_SEPARATOR, trimmed, true);
    }

    fn push_text(&self, separator: &str, text: &str, flush_now: bool) {
        let (activity, reply_changed) = {
            let mut state = self.lock();
            if !state.text.is_empty() {
                state.text.push_str(separator);
            }
            state.text.push_str(text);
            let (reply, _) = extract_user_reply(&state.text);
            let reply_changed = reply.is_some() && reply != state.user_reply;
            if reply_changed {
                state.user_reply = reply;
            }
            let activity = state.visible(&state.turn);
            let has_visible = activity.partial_text.is_some();
            let first_visible = has_visible && !state.had_visible_text;
            if has_visible {
                state.had_visible_text = true;
            }
            let now = Instant::now();
            let due = state
                .last_text_emit
                .is_none_or(|prev| now.duration_since(prev) >= LIVE_TEXT_EMIT_INTERVAL);
            if !reply_changed && !first_visible && !(has_visible && (flush_now || due)) {
                return;
            }
            state.last_text_emit = Some(now);
            (activity, reply_changed)
        };
        if reply_changed {
            if let Some(progress) = &self.progress {
                progress.activity(&without_partial(&activity));
            }
        }
        self.emit(activity);
    }

    pub(super) fn emit(&self, activity: TurnActivity) {
        match &*self.stage {
            SegmentStage::Room { speaker, .. } => {
                let event = EphemeralActivityEvent { speaker: speaker.clone(), activity };
                let _ = self.app.emit(EPHEMERAL_ACTIVITY_EVENT, event);
            }
            SegmentStage::Team { key, item_id, .. } => {
                let event = VokiaEvent::AgentActivity {
                    agent: key.agent.clone(),
                    project_id: key.project_id,
                    activity,
                    item_id: item_id.clone(),
                };
                let _ = emit(&self.app, event);
            }
        }
    }

    // Congela o que foi feito até aqui e devolve para virar mensagem; o que vier depois começa outro trecho.
    pub(crate) fn split(&self) -> EphemeralProgress {
        self.cut(true)
    }

    // O mesmo corte num turno parado: nada continua depois dele.
    pub(crate) fn seal(&self) -> EphemeralProgress {
        self.cut(false)
    }

    fn cut(&self, turn_goes_on: bool) -> EphemeralProgress {
        let (recap, live) = {
            let mut state = self.lock();
            let recap = state.split(turn_goes_on);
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
        activity.partial_text = None;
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

fn without_partial(activity: &TurnActivity) -> TurnActivity {
    let mut copy = activity.clone();
    copy.partial_text = None;
    copy
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use serde_json::Value;
    use tauri::Listener;

    use crate::agents::Agent;
    use crate::claude::{ToolActivity, ToolCategory, ToolStatus, TurnActivity};
    use crate::commands::ephemeral::EPHEMERAL_ACTIVITY_EVENT;
    use crate::events::EVENT_NAME;
    use crate::mcp::support::build_app;
    use crate::orchestrator::console::{ConsoleSink, RoomSpeaker};
    use crate::session_key::SessionKey;

    use super::{live_partial_text, TurnSegment};

    #[test]
    fn live_partial_text_oculta_tags_internas_completas_e_abertas() {
        assert_eq!(live_partial_text(""), None);
        assert_eq!(live_partial_text("   \n "), None);
        assert_eq!(live_partial_text("<thread_title>Titulo"), None);
        assert_eq!(live_partial_text("<thread_"), None);
        assert_eq!(
            live_partial_text("<thread_title>Titulo curto</thread_title>\nPrimeira parte."),
            Some("Primeira parte.".to_string())
        );
        assert_eq!(
            live_partial_text("<user_reply>Ja estou vendo</user_reply>\n\nProgresso real"),
            Some("Progresso real".to_string())
        );
        assert_eq!(
            live_partial_text("Texto inicial <user_reply>em andamento"),
            Some("Texto inicial".to_string())
        );
    }

    #[test]
    fn room_segment_emite_texto_incremental_e_limpa_ao_dividir_ou_finalizar() {
        let dir = std::env::temp_dir().join(format!("vokia-seg-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let app = build_app(&dir);
        let captured = Arc::new(Mutex::new(Vec::<Value>::new()));
        let sink = Arc::clone(&captured);
        let _listener = app.listen(EPHEMERAL_ACTIVITY_EVENT, move |event| {
            if let Ok(value) = serde_json::from_str::<Value>(event.payload()) {
                sink.lock().unwrap().push(value);
            }
        });

        let segment = TurnSegment::room(
            app.handle(),
            RoomSpeaker {
                room_id: "room-1".to_string(),
                agent_id: "antigravity".to_string(),
                agent_name: "Antigravity".to_string(),
            },
            None,
        );
        segment.text_delta("<thread_title>Release 0.50");
        assert!(captured.lock().unwrap().is_empty());

        segment.text_delta(".4</thread_title>\nVersao atualizada.");
        segment.text_block("Workflow em andamento.");

        let events = captured.lock().unwrap().clone();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["activity"]["partialText"].as_str(), Some("Versao atualizada."));
        assert_eq!(
            events[1]["activity"]["partialText"].as_str(),
            Some("Versao atualizada.\n\nWorkflow em andamento.")
        );

        let recap = segment.split();
        assert_eq!(recap.activity.partial_text, None);

        let (_, final_activity) = segment.finish("Release publicada.", TurnActivity::default());
        assert!(final_activity.is_none());
        crate::mcp::support::remove_app_data(&app);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn console_sink_da_equipe_emite_partial_text_e_preserva_com_ferramentas() {
        let dir = std::env::temp_dir().join(format!("vokia-sink-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let app = build_app(&dir);
        let captured = Arc::new(Mutex::new(Vec::<Value>::new()));
        let sink = Arc::clone(&captured);
        let _listener = app.listen(EVENT_NAME, move |event| {
            if let Ok(value) = serde_json::from_str::<Value>(event.payload()) {
                if value["type"].as_str() == Some("agent-activity") {
                    sink.lock().unwrap().push(value);
                }
            }
        });

        let console = ConsoleSink::new(
            app.handle(),
            SessionKey {
                project_id: 1,
                agent: Agent::argo(),
            },
            Some("C1".to_string()),
        );
        console.reply_block("Primeiro bloco parcial.");
        console.live_activity(TurnActivity {
            tools: vec![ToolActivity {
                call_id: "t1".to_string(),
                name: "Read".to_string(),
                category: ToolCategory::Read,
                target: "main.rs".to_string(),
                status: ToolStatus::Ok,
                description: None,
                added: None,
                removed: None,
                change: None,
                duration_ms: Some(10),
                detail: None,
                result: None,
                exit_code: None,
                args: None,
            }],
            ..TurnActivity::default()
        });

        let events = captured.lock().unwrap().clone();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["activity"]["partialText"].as_str(), Some("Primeiro bloco parcial."));
        assert_eq!(events[1]["activity"]["partialText"].as_str(), Some("Primeiro bloco parcial."));
        assert_eq!(events[1]["activity"]["tools"].as_array().map(Vec::len), Some(1));

        let persisted = console.take_last_activity().expect("atividade registrada");
        assert_eq!(persisted.partial_text, None);
        crate::mcp::support::remove_app_data(&app);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
