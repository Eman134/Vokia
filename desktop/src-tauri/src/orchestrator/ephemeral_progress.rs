use std::sync::{Arc, Mutex as StdMutex, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Manager};

use crate::claude::{ToolActivity, ToolStatus, TurnActivity};
use crate::commands::ephemeral::{emit_assistant_message, extract_thread_title, is_default_room_title};
use crate::db::{Db, DbState, EphemeralProgress, InFlightEphemeralTurn, EPHEMERAL_RUN_INTERRUPTED};
use crate::i18n::{self, Locale};

const SAVE_INTERVAL: Duration = Duration::from_millis(500);
const BLOCK_SEPARATOR: &str = "\n\n";
const USER: &str = "user";
const RESUME_TOOLS_LIMIT: usize = 40;
const RESUME_TEXT_MAX_CHARS: usize = 6_000;

#[derive(Default)]
struct RecorderState {
    progress: EphemeralProgress,
    save_scheduled: bool,
    closed: bool,
}

// Guarda no banco, enquanto o agente responde, o que ele já escreveu e as ferramentas que usou.
#[derive(Clone)]
pub(super) struct ProgressRecorder {
    app: AppHandle,
    room_id: String,
    state: Arc<StdMutex<RecorderState>>,
}

impl ProgressRecorder {
    pub(super) fn new(app: &AppHandle, room_id: &str) -> Self {
        Self { app: app.clone(), room_id: room_id.to_string(), state: Arc::default() }
    }

    pub(super) fn reset(&self) {
        self.lock().progress = EphemeralProgress::default();
    }

    pub(super) fn activity(&self, activity: &TurnActivity) {
        self.update(|progress| progress.activity = activity.clone());
    }

    pub(super) fn text_delta(&self, delta: &str) {
        self.update(|progress| progress.text.push_str(delta));
    }

    pub(super) fn text_block(&self, block: &str) {
        self.update(|progress| {
            if !progress.text.is_empty() {
                progress.text.push_str(BLOCK_SEPARATOR);
            }
            progress.text.push_str(block.trim());
        });
    }

    // Última gravação do turno; depois dela uma gravação agendada não pode mais escrever sobre o turno seguinte.
    pub(super) fn close(&self) {
        let mut state = self.lock();
        if !state.closed {
            self.save(&state.progress);
            state.closed = true;
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, RecorderState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn update(&self, change: impl FnOnce(&mut EphemeralProgress)) {
        let mut state = self.lock();
        change(&mut state.progress);
        if state.save_scheduled || state.closed {
            return;
        }
        state.save_scheduled = true;
        let recorder = self.clone();
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(SAVE_INTERVAL).await;
            let mut state = recorder.lock();
            state.save_scheduled = false;
            if !state.closed {
                recorder.save(&state.progress);
            }
        });
    }

    fn save(&self, progress: &EphemeralProgress) {
        if let Some(db) = self.app.state::<DbState>().db() {
            // Gravação auxiliar: falhar aqui não pode derrubar o turno do agente.
            let _ = db.save_ephemeral_progress(&self.room_id, progress);
        }
    }
}

pub(crate) struct SettledTurn {
    pub interrupted: Option<InFlightEphemeralTurn>,
    pub title: Option<String>,
}

// Turno que não chegou ao fim: o que já foi feito vira mensagem da thread, e o parado pelo usuário pode ser retomado.
pub(crate) fn settle_unfinished_turn(app: &AppHandle, db: &Db, room_id: &str, stopped: bool) -> SettledTurn {
    let title = publish_partial_message(app, db, room_id);
    let interrupted = if stopped {
        db.interrupt_ephemeral_run(room_id).ok().flatten()
    } else {
        let _ = db.delete_ephemeral_run(room_id);
        None
    };
    SettledTurn { interrupted, title }
}

// Turnos que o fechamento do app cortou: o banco já os marcou como interrompidos ao abrir.
pub(super) fn publish_interrupted_turns(app: &AppHandle, db: &Db) {
    for turn in db.list_ephemeral_runs(EPHEMERAL_RUN_INTERRUPTED).unwrap_or_default() {
        publish_partial_message(app, db, &turn.room_id);
    }
}

fn publish_partial_message(app: &AppHandle, db: &Db, room_id: &str) -> Option<String> {
    let (agent, progress) = db.unposted_ephemeral_progress(room_id).ok().flatten()?;
    let (title, text) = extract_thread_title(&progress.text);
    let activity = settled(progress.activity);
    let activity = (!is_blank(&activity)).then(|| serde_json::to_string(&activity).ok()).flatten();
    if text.trim().is_empty() && activity.is_none() {
        return None;
    }
    let message = db
        .post_ephemeral_progress(room_id, &agent, USER, text.trim(), activity.as_deref())
        .ok()?;
    emit_assistant_message(app, room_id, message);
    let room = db.read_ephemeral_room(room_id).ok().flatten()?;
    title
        .filter(|_| is_default_room_title(&room.title))
        .and_then(|title| db.rename_ephemeral_room(room_id, &title).ok())
        .map(|room| room.title)
}

fn is_blank(activity: &TurnActivity) -> bool {
    activity.tools.is_empty() && activity.thinking_text.is_none() && activity.plan.is_none()
}

// Ferramenta que ainda rodava não terminou: na conversa ela não pode seguir como em andamento.
fn settled(mut activity: TurnActivity) -> TurnActivity {
    activity.current_step_label = None;
    for tool in &mut activity.tools {
        if tool.status == ToolStatus::Running {
            tool.status = ToolStatus::Failed;
        }
    }
    activity
}

// None quando nada foi feito antes da interrupção: basta reenviar o pedido.
pub(crate) fn resume_prompt(
    locale: Locale,
    agent: &str,
    user_text: &str,
    progress: &EphemeralProgress,
) -> Option<String> {
    let (_, text) = extract_thread_title(&progress.text);
    let text = text.trim();
    let tools = &progress.activity.tools;
    if text.is_empty() && tools.is_empty() {
        return None;
    }
    let mut sections = Vec::new();
    if !tools.is_empty() {
        let recent = &tools[tools.len().saturating_sub(RESUME_TOOLS_LIMIT)..];
        let lines: Vec<String> = recent.iter().map(|tool| tool_line(locale, tool)).collect();
        sections.push(i18n::format(locale, "ephemeral.resumeTools", &[("tools", &lines.join("\n"))]));
    }
    if !text.is_empty() {
        sections.push(i18n::format(locale, "ephemeral.resumeText", &[("text", tail(text, RESUME_TEXT_MAX_CHARS))]));
    }
    Some(i18n::format(
        locale,
        "ephemeral.resumePrompt",
        &[("agent", agent), ("userText", user_text), ("progress", &sections.join(BLOCK_SEPARATOR))],
    ))
}

fn tool_line(locale: Locale, tool: &ToolActivity) -> String {
    let status = match tool.status {
        ToolStatus::Ok => "ephemeral.resumeToolDone",
        ToolStatus::Failed => "ephemeral.resumeToolFailed",
        ToolStatus::Running => "ephemeral.resumeToolUnfinished",
    };
    let detail = tool.args.as_deref().unwrap_or(&tool.target);
    format!("- {} {} ({})", tool.name, detail, i18n::text(locale, status))
}

fn tail(text: &str, max_chars: usize) -> &str {
    let skipped = text.chars().count().saturating_sub(max_chars);
    text.char_indices().nth(skipped).map_or("", |(start, _)| &text[start..])
}
