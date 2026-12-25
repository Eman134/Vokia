use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::commands::ephemeral::emit_assistant_message;
use crate::db::{Db, DbState, GENERAL_CHANNEL_ID};
use crate::events::Speaker;
use crate::i18n::{self, locale_from_app, Locale};
use crate::orchestrator::{emit_message, MessageScope};

const MAX_REQUESTS: usize = 100;
const MAX_TEXT_CHARS: usize = 600;

#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CallRequestStatus {
    Done,
    Waiting,
    Running,
    Failed,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CallRecapRequest {
    text: String,
    sent_at: i64,
    status: CallRequestStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    outcome: Option<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CallRecap {
    started_at: i64,
    ended_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    document_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    document_title: Option<String>,
    requests: Vec<CallRecapRequest>,
}

impl CallRecap {
    fn bounded(mut self) -> CallRecap {
        self.requests.truncate(MAX_REQUESTS);
        for request in &mut self.requests {
            request.text = clipped(&request.text);
            request.outcome = request.outcome.as_deref().map(clipped);
        }
        self
    }

    // Espelha team/message/callRecapBlock.ts: a conversa troca o marcador pelo card.
    fn message(&self, locale: Locale) -> Result<String, serde_json::Error> {
        let payload = serde_json::to_string(self)?.replace("-->", "--\\u003e");
        let intro = i18n::text(locale, "commands.callRecap.intro");
        Ok(format!("{intro}\n\n<!-- vokia:call-recap:{payload} -->"))
    }
}

fn clipped(text: &str) -> String {
    text.trim().chars().take(MAX_TEXT_CHARS).collect()
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PostCallRecapArgs {
    pub(crate) agent: String,
    #[serde(default)]
    project_id: Option<i64>,
    #[serde(default)]
    channel_id: Option<i64>,
    #[serde(default)]
    item_id: Option<String>,
    #[serde(default)]
    room_id: Option<String>,
    recap: CallRecap,
}

pub(crate) fn post_call_recap_exec(app: &AppHandle, args: PostCallRecapArgs) -> Result<(), String> {
    let locale = locale_from_app(app);
    if args.recap.requests.is_empty() {
        return Err(i18n::text(locale, "commands.callRecap.empty").to_string());
    }
    let agent = known_agent(app, &args.agent, locale)?;
    let post_failed = || i18n::text(locale, "commands.callRecap.postFailed").to_string();
    let text = args.recap.bounded().message(locale).map_err(|_| post_failed())?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|_| post_failed())?;

    if let Some(room_id) = args.room_id.as_deref() {
        ensure_room(db, room_id, args.project_id, locale)?;
        let message = db
            .append_ephemeral_message(room_id, agent.as_str(), "user", &text, None, None)
            .map_err(|_| post_failed())?;
        emit_assistant_message(app, room_id, message);
        return Ok(());
    }

    let project_id = args
        .project_id
        .ok_or_else(|| i18n::text(locale, "commands.callRecap.scope").to_string())?;
    let scope = MessageScope { channel_id: args.channel_id, item_id: args.item_id.as_deref() };
    ensure_scope(db, project_id, &scope, locale)?;
    emit_message(app, project_id, Speaker::from(agent), Speaker::User, &text, scope, None, None, None)
        .map_err(|_| post_failed())
}

fn known_agent(app: &AppHandle, id: &str, locale: Locale) -> Result<Agent, String> {
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|error| error.to_string())?;
    team.named(id)
        .ok_or_else(|| i18n::format(locale, "commands.channels.unknownAgent", &[("id", id)]))
}

fn ensure_room(db: &Db, room_id: &str, project_id: Option<i64>, locale: Locale) -> Result<(), String> {
    let room = db.read_ephemeral_room(room_id).map_err(|error| error.to_string())?;
    // Um agente vem com o projeto vinculado: ele não escreve em conversa livre de outro projeto.
    if room.is_some_and(|room| project_id.is_none() || room.project_id == project_id) {
        return Ok(());
    }
    Err(i18n::format(locale, "commands.callRecap.roomNotFound", &[("id", room_id)]))
}

fn ensure_scope(db: &Db, project_id: i64, scope: &MessageScope<'_>, locale: Locale) -> Result<(), String> {
    if let Some(item_id) = scope.item_id {
        let items = db.list_backlog(project_id).map_err(|error| error.to_string())?.items;
        if !items.iter().any(|item| item.id == item_id) {
            return Err(i18n::format(locale, "commands.callRecap.itemNotFound", &[("id", item_id)]));
        }
    }
    if let Some(channel_id) = scope.channel_id.filter(|id| *id != GENERAL_CHANNEL_ID) {
        db.read_channel(project_id, channel_id).map_err(|_| {
            i18n::format(locale, "commands.callRecap.channelNotFound", &[("id", &channel_id.to_string())])
        })?;
    }
    Ok(())
}

#[tauri::command]
pub fn post_call_recap(app: AppHandle, args: PostCallRecapArgs) -> Result<(), String> {
    post_call_recap_exec(&app, args)
}
