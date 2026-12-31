use tauri::{AppHandle, Manager};

use crate::claude::{ToolActivity, ToolStatus, TurnActivity};
use crate::commands::ephemeral::{apply_agent_title, emit_assistant_message, extract_thread_title};
use crate::events::Speaker;
use crate::db::{
    Db, DbError, DbState, EphemeralMessage, EphemeralProgress, InFlightEphemeralTurn, EPHEMERAL_RUN_INTERRUPTED,
};
use crate::i18n::{self, Locale};

use super::emit::{emit_message, MessageScope};
use super::error::FlowError;
use super::turn_segment::{extract_user_reply, SegmentStage, TurnSegment};

const BLOCK_SEPARATOR: &str = "\n\n";
const USER: &str = "user";
const RESUME_TOOLS_LIMIT: usize = 40;
const RESUME_TEXT_MAX_CHARS: usize = 6_000;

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

// O mesmo para card e canal: o trecho guardado entra na conversa em que o agente escrevia.
pub(crate) fn publish_interrupted_segments(db: &Db) -> Result<(), DbError> {
    for mut segment in db.live_segments()? {
        match Recap::of(std::mem::take(&mut segment.progress)) {
            Some(recap) => db.post_live_segment(&segment, &recap.text, recap.activity.as_ref())?,
            None => db.delete_live_segment(segment.id)?,
        }
    }
    Ok(())
}

fn publish_partial_message(app: &AppHandle, db: &Db, room_id: &str) -> Option<String> {
    let (agent, progress) = db.unposted_ephemeral_progress(room_id).ok().flatten()?;
    publish_progress(app, db, room_id, progress, |text, activity| {
        db.post_ephemeral_progress(room_id, &agent, USER, text, activity)
    })
}

// O usuário escreveu com o turno em andamento: o que o agente fez até ali entra na conversa antes da mensagem dele.
pub(crate) fn publish_recap(app: &AppHandle, db: &Db, segment: &TurnSegment) {
    publish_segment(app, db, segment, segment.split());
}

// O turno acabou antes da resposta: o que o agente já tinha feito fica na conversa do card ou canal, como na thread.
pub(crate) fn publish_unfinished_turn(app: &AppHandle, db: &Db, segment: &TurnSegment) {
    publish_segment(app, db, segment, segment.seal());
}

// Parado pelo usuário, o Parar já publicou; com o app fechando, o trecho guardado sai na próxima abertura.
pub(crate) fn publish_failed_turn(app: &AppHandle, error: &FlowError, segment: &TurnSegment) {
    if error.is_interrupted() || segment.is_frozen() {
        return;
    }
    if let Some(db) = app.state::<DbState>().db() {
        publish_unfinished_turn(app, db, segment);
    }
}

fn publish_segment(app: &AppHandle, db: &Db, segment: &TurnSegment, progress: EphemeralProgress) {
    match segment.stage() {
        SegmentStage::Room { speaker, .. } => {
            publish_progress(app, db, &speaker.room_id, progress, |text, activity| {
                db.append_ephemeral_message(&speaker.room_id, &speaker.agent_id, USER, text, activity, None)
            });
        }
        SegmentStage::Team { key, item_id, channel_id } => {
            let Some(recap) = Recap::of(progress) else { return };
            let scope = MessageScope { channel_id: *channel_id, item_id: item_id.as_deref() };
            let from = Speaker::from(key.agent.clone());
            // Nem a mensagem do usuário nem o Parar podem falhar porque o trecho não foi gravado.
            let _ = emit_message(app, key.project_id, from, Speaker::User, &recap.text, scope, recap.activity, None, None);
        }
    }
}

// O que de um trecho vira mensagem do agente na conversa.
struct Recap {
    title: Option<String>,
    text: String,
    activity: Option<TurnActivity>,
}

impl Recap {
    fn of(progress: EphemeralProgress) -> Option<Self> {
        let (title, text) = extract_thread_title(&progress.text);
        let (_, text) = extract_user_reply(&text);
        let text = text.trim().to_string();
        let activity = settled(progress.activity);
        let activity = (!activity.is_blank()).then_some(activity);
        (!text.is_empty() || activity.is_some()).then_some(Self { title, text, activity })
    }
}

fn publish_progress(
    app: &AppHandle,
    db: &Db,
    room_id: &str,
    progress: EphemeralProgress,
    insert: impl FnOnce(&str, Option<&str>) -> Result<EphemeralMessage, DbError>,
) -> Option<String> {
    let recap = Recap::of(progress)?;
    let activity = recap.activity.and_then(|activity| serde_json::to_string(&activity).ok());
    let message = insert(&recap.text, activity.as_deref()).ok()?;
    emit_assistant_message(app, room_id, message);
    recap.title.and_then(|title| apply_agent_title(app, db, room_id, &title))
}

// Ferramenta que ainda rodava não terminou: na conversa ela não pode seguir como em andamento.
fn settled(mut activity: TurnActivity) -> TurnActivity {
    activity.current_step_label = None;
    activity.partial_text = None;
    for tool in &mut activity.tools {
        if tool.status == ToolStatus::Running {
            tool.status = ToolStatus::Failed;
        }
    }
    activity
}

// Com mensagens no meio do turno, o progresso guardado é só o do último trecho: os anteriores estão na conversa.
pub(crate) fn whole_turn(
    history: &[EphemeralMessage],
    turn: &InFlightEphemeralTurn,
    last: EphemeralProgress,
) -> (String, EphemeralProgress) {
    let origin = history.iter().rposition(|message| message.from_agent == USER && message.text == turn.text);
    let steered = history.iter().rposition(|message| message.from_agent == USER);
    let (Some(origin), Some(steered)) = (origin, steered) else {
        return (turn.text.clone(), last);
    };
    let mut requests = vec![turn.text.as_str()];
    let mut texts = Vec::new();
    let mut tools = Vec::new();
    for message in &history[origin + 1..steered.max(origin) + 1] {
        if message.from_agent == USER {
            requests.push(&message.text);
        } else if message.to_agent == USER && turn.agent_id.as_ref() == Some(&message.from_agent) {
            texts.push(message.text.as_str());
            let recap = message.activity.as_deref().and_then(|raw| serde_json::from_str::<TurnActivity>(raw).ok());
            tools.extend(recap.unwrap_or_default().tools);
        }
    }
    texts.push(&last.text);
    tools.extend(last.activity.tools);
    let text = texts.into_iter().filter(|text| !text.trim().is_empty()).collect::<Vec<_>>().join(BLOCK_SEPARATOR);
    let activity = TurnActivity { tools, ..TurnActivity::default() };
    (requests.join(BLOCK_SEPARATOR), EphemeralProgress { text, activity })
}

// None quando nada foi feito antes da interrupção: basta reenviar o pedido.
pub(crate) fn resume_prompt(
    locale: Locale,
    agent: &str,
    user_text: &str,
    progress: &EphemeralProgress,
) -> Option<String> {
    let (_, text) = extract_thread_title(&progress.text);
    let (reply, rest) = extract_user_reply(&text);
    let text = [reply.unwrap_or_default(), rest].join(BLOCK_SEPARATOR);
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
