use tauri::{AppHandle, Manager};

use crate::agents::{Agent, Team};
use crate::db::DbState;

use super::super::prompts::{channel_note, general_channel_note};

const GENERAL_CHANNEL_ID: i64 = 0;

pub(super) struct FoundChannel {
    pub(super) id: i64,
    pub(super) note: String,
}

// Id de canal excluído ou de outro projeto vira "sem canal": o pedido segue normalmente.
pub(super) fn find_channel(
    app: &AppHandle,
    project_id: i64,
    channel_id: Option<i64>,
    team: &Team,
) -> Option<FoundChannel> {
    let locale = crate::i18n::locale_from_app(app);
    let wanted = channel_id?;
    if wanted == GENERAL_CHANNEL_ID {
        return Some(FoundChannel {
            id: GENERAL_CHANNEL_ID,
            note: general_channel_note(locale),
        });
    }
    let channels = app.state::<DbState>().db()?.list_channels(project_id).ok()?;
    let channel = channels.into_iter().find(|channel| channel.id == wanted)?;
    let members: Vec<Agent> = channel
        .members
        .iter()
        .filter_map(|member| Agent::from_stored(member))
        .filter(|agent| team.profile(agent).is_some())
        .collect();
    let names: Vec<String> = members.iter().map(|agent| team.name_of(agent).to_string()).collect();
    let outside: Vec<String> = team
        .ids()
        .filter(|agent| !members.contains(agent))
        .filter_map(|agent| team.profile(agent).map(|p| format!("{} ({}: {})", p.name, p.id, p.role)))
        .collect();
    let mut note = channel_note(&channel.name, &names, &outside, locale);
    let instructions = channel.instructions.trim();
    if !instructions.is_empty() {
        note.push_str(&crate::i18n::format(
            locale,
            "orchestrator.channelInstructionsBlock",
            &[("channel", &channel.name), ("instructions", instructions)],
        ));
    }
    Some(FoundChannel { id: channel.id, note })
}

pub(super) fn with_channel_note(request: &str, channel: Option<&FoundChannel>) -> String {
    match channel {
        Some(found) => format!("{request}\n{}", found.note),
        None => request.to_string(),
    }
}
