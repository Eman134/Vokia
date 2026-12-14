use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::db::{Channel, DbState, GENERAL_CHANNEL_ID};
use crate::events::Speaker;
use crate::i18n::{locale_from_app, tr, Locale};
use crate::orchestrator::{emit_message, MessageScope};

const GENERAL_CHANNEL: &str = "geral";
const NAME_MIN_CHARS: usize = 2;
const NAME_MAX_CHARS: usize = 32;
const MIN_MEMBERS: usize = 2;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListChannelsArgs {
    pub project_id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateChannelArgs {
    pub project_id: i64,
    pub name: String,
    pub members: Vec<String>,
    #[serde(default)]
    pub instructions: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateChannelArgs {
    pub project_id: i64,
    pub id: i64,
    pub name: String,
    pub members: Vec<String>,
    #[serde(default)]
    pub instructions: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeleteChannelArgs {
    pub project_id: i64,
    pub id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArchiveChannelArgs {
    pub project_id: i64,
    pub id: i64,
    pub archived: bool,
}

pub(crate) fn list_channels_exec(
    app: &AppHandle,
    args: ListChannelsArgs,
) -> Result<Vec<Channel>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_channels(args.project_id)
        .map_err(|error| error.to_string())
}

pub(crate) fn create_channel_exec(
    app: &AppHandle,
    args: CreateChannelArgs,
) -> Result<Channel, String> {
    let locale = locale_from_app(app);
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|error| error.to_string())?;
    let (name, members) = normalize_channel_with_locale(
        &args.name,
        &args.members,
        |id| Agent::from_stored(id).is_some_and(|agent| team.profile(&agent).is_some()),
        locale,
    )?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.create_channel_with_instructions(
        args.project_id,
        &name,
        &members,
        args.instructions.as_deref().unwrap_or(""),
    )
    .map_err(|error| error.to_string())
}

pub(crate) fn update_channel_exec(
    app: &AppHandle,
    args: UpdateChannelArgs,
) -> Result<Channel, String> {
    let locale = locale_from_app(app);
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|error| error.to_string())?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let existing = db
        .read_channel(args.project_id, args.id)
        .map_err(|error| error.to_string())?;
    let min_members = if existing.team_id.is_some() { 0 } else { MIN_MEMBERS };
    let (name, members) = normalize_channel_with_min(
        &args.name,
        &args.members,
        |id| Agent::from_stored(id).is_some_and(|agent| team.profile(&agent).is_some()),
        locale,
        min_members,
    )?;
    db.update_channel_with_instructions(
        args.project_id,
        args.id,
        &name,
        &members,
        args.instructions.as_deref().unwrap_or(""),
    )
    .map_err(|error| error.to_string())
}

pub(crate) fn archive_channel_exec(
    app: &AppHandle,
    args: ArchiveChannelArgs,
) -> Result<Channel, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.set_channel_archived(args.project_id, args.id, args.archived)
        .map_err(|error| error.to_string())
}

pub(crate) fn delete_channel_exec(app: &AppHandle, args: DeleteChannelArgs) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.delete_channel(args.project_id, args.id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn list_channels(app: AppHandle, project_id: i64) -> Result<Vec<Channel>, String> {
    list_channels_exec(&app, ListChannelsArgs { project_id })
}

#[tauri::command]
pub fn create_channel(
    app: AppHandle,
    project_id: i64,
    name: String,
    members: Vec<String>,
    instructions: Option<String>,
) -> Result<Channel, String> {
    create_channel_exec(
        &app,
        CreateChannelArgs {
            project_id,
            name,
            members,
            instructions,
        },
    )
}

#[tauri::command]
pub fn update_channel(
    app: AppHandle,
    project_id: i64,
    id: i64,
    name: String,
    members: Vec<String>,
    instructions: Option<String>,
) -> Result<Channel, String> {
    update_channel_exec(
        &app,
        UpdateChannelArgs {
            project_id,
            id,
            name,
            members,
            instructions,
        },
    )
}

#[tauri::command]
pub fn delete_channel(app: AppHandle, project_id: i64, id: i64) -> Result<(), String> {
    delete_channel_exec(&app, DeleteChannelArgs { project_id, id })
}

#[tauri::command]
pub fn archive_channel(
    app: AppHandle,
    project_id: i64,
    id: i64,
    archived: bool,
) -> Result<Channel, String> {
    archive_channel_exec(
        &app,
        ArchiveChannelArgs {
            project_id,
            id,
            archived,
        },
    )
}

#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn normalize_channel(
    name: &str,
    members: &[String],
    is_agent: impl Fn(&str) -> bool,
) -> Result<(String, Vec<String>), String> {
    normalize_channel_with_locale(name, members, is_agent, Locale::PtBr)
}

pub(crate) fn normalize_channel_with_locale(
    name: &str,
    members: &[String],
    is_agent: impl Fn(&str) -> bool,
    locale: Locale,
) -> Result<(String, Vec<String>), String> {
    normalize_channel_with_min(name, members, is_agent, locale, MIN_MEMBERS)
}

fn normalize_channel_with_min(
    name: &str,
    members: &[String],
    is_agent: impl Fn(&str) -> bool,
    locale: Locale,
    min_members: usize,
) -> Result<(String, Vec<String>), String> {
    let name = normalize_name(name, locale)?;
    let mut distinct: Vec<String> = Vec::with_capacity(members.len());
    for id in members {
        if !is_agent(id) {
            return Err(match locale {
                Locale::PtBr => format!("Agente desconhecido: {id}."),
                Locale::EnUs => format!("Unknown agent: {id}."),
            });
        }
        if !distinct.contains(id) {
            distinct.push(id.clone());
        }
    }
    if distinct.len() < min_members {
        return Err(tr(
            locale,
            "Um canal precisa de pelo menos 2 agentes.",
            "A channel needs at least 2 agents.",
        )
        .to_string());
    }
    Ok((name, distinct))
}

// Aceita "#Nome" e "Nome" e devolve o nome do canal como é gravado.
fn plain_name(raw: &str) -> String {
    let trimmed = raw.trim();
    trimmed.strip_prefix('#').unwrap_or(trimmed).to_lowercase()
}

// Agente escreve no canal do projeto como o usuário: a mensagem vai ao feed com o canal; só membros escrevem.
pub(crate) fn post_agent_message(
    app: &AppHandle,
    project_id: i64,
    agent: &Agent,
    channel: &str,
    text: &str,
) -> Result<(), String> {
    let locale = locale_from_app(app);
    let post_failed = || {
        tr(
            locale,
            "Não foi possível gravar a mensagem agora. Tente de novo mais tarde.",
            "Could not save the message right now. Please try again later.",
        )
        .to_string()
    };
    let text = text.trim();
    if text.is_empty() {
        return Err(tr(
            locale,
            "O texto da mensagem não pode ser vazio.",
            "Message text cannot be empty.",
        )
        .to_string());
    }
    let name = plain_name(channel);
    // O #geral não é uma linha de `list_channels`: é o canal 0, aberto a todos os agentes.
    let channel_id = if name == GENERAL_CHANNEL {
        Some(GENERAL_CHANNEL_ID)
    } else {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|_| post_failed())?;
        let channels = db.list_channels(project_id).map_err(|_| post_failed())?;
        let found = channels
            .into_iter()
            .find(|candidate| candidate.archived_at.is_none() && candidate.name == name)
            .ok_or_else(|| match locale {
                Locale::PtBr => format!("O canal #{name} não existe neste projeto."),
                Locale::EnUs => format!("Channel #{name} does not exist in this project."),
            })?;
        if !found.members.iter().any(|member| member == agent.as_str()) {
            return Err(tr(
                locale,
                "Você não é membro deste canal.",
                "You are not a member of this channel.",
            )
            .to_string());
        }
        Some(found.id)
    };
    emit_message(
        app,
        project_id,
        Speaker::from(agent.clone()),
        Speaker::User,
        text,
        MessageScope {
            channel_id,
            item_id: None,
        },
        None,
        None,
        None,
    )
    .map_err(|_| post_failed())
}

fn normalize_name(raw: &str, locale: Locale) -> Result<String, String> {
    let name = plain_name(raw);
    let length = name.chars().count();
    let valid_chars = name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if !(NAME_MIN_CHARS..=NAME_MAX_CHARS).contains(&length) || !valid_chars || name.starts_with('-')
    {
        return Err(tr(
            locale,
            "Nome de canal inválido: use de 2 a 32 letras minúsculas, números ou hífen.",
            "Invalid channel name: use 2 to 32 lowercase letters, numbers, or hyphens.",
        )
        .to_string());
    }
    if name == GENERAL_CHANNEL {
        return Err(tr(
            locale,
            "O canal #geral já existe.",
            "The #geral channel already exists.",
        )
        .to_string());
    }
    Ok(name)
}

#[cfg(test)]
#[path = "../../tests/commands_channels_tests.rs"]
mod tests;
