use std::path::PathBuf;

use tauri::{AppHandle, Emitter, Manager};

use crate::agents::{Agent, AgentRegistry, Team};
use crate::db::{Db, DbError, EphemeralMessage, EphemeralRoom, OrchestrationSnapshot};
use crate::i18n::{self, locale_from_app, Locale};
use crate::orchestrator::ephemeral_context::{
    build_flow_context_anchor, match_room_flow,
};
use crate::orchestrator::ephemeral_prompt::{delegated_prompt, history_block, ThreadPrompt};
use crate::orchestrator::ephemeral_routing::{
    build_roster_summary, pick_initial_member, resolve_member, ResolvedMember,
};
use crate::orchestrator::ephemeral_runtime::{has_ephemeral_session, room_dir, RoomStop};
use crate::orchestrator::ephemeral_turn::{
    interrupted_message, run_ephemeral_turn, EphemeralTurnOutput, EphemeralTurnRequest,
};
use crate::orchestrator::turn_plan::next_turn_id;
use crate::providers::{CommandInvocation, ProviderRegistry};

use super::delegation::{collect_approved_delegations, ApprovedDelegations, DelegationFilterArgs};
use super::title::{apply_agent_title, extract_thread_title, is_replaceable_title, name_from_request};
use super::{
    EphemeralAssistantMessageEvent, EphemeralTurnResult, EphemeralUserMessageEvent,
    EPHEMERAL_ASSISTANT_MESSAGE_EVENT, EPHEMERAL_USER_MESSAGE_EVENT,
};

const MAX_DELEGATION_HOPS: usize = 4;
const HISTORY_LIMIT: i64 = 24;
pub(super) const USER: &str = "user";

pub(super) struct RoomMessage {
    pub(super) room_id: String,
    pub(super) text: String,
    pub(super) prompt: Option<String>,
    pub(super) cwd_override: Option<String>,
    // Turno retomado depois de fechar o app: a mensagem do usuário já está na thread.
    pub(super) recorded: bool,
}

enum NextHop {
    Continue,
    Finished,
}

// Um envio do usuário na thread, do primeiro agente até a última delegação dele.
pub(super) struct RoomTurn<'a> {
    pub(super) turn_id: String,
    pub(super) app: &'a AppHandle,
    pub(super) db: &'a Db,
    pub(super) locale: Locale,
    pub(super) room: EphemeralRoom,
    pub(super) team: Option<Team>,
    pub(super) member: ResolvedMember,
    pub(super) direct_provider: bool,
    pub(super) user_text: String,
    command: Option<CommandInvocation>,
    pub(super) stop: RoomStop,
    orchestration: Option<OrchestrationSnapshot>,
    history: Vec<EphemeralMessage>,
    cwd: PathBuf,
    cwd_override: Option<String>,
    prompt: String,
    opening_prompt: Option<String>,
    request_text: String,
    last_message: Option<EphemeralMessage>,
    title: Option<String>,
}

impl<'a> RoomTurn<'a> {
    pub(super) fn open(app: &'a AppHandle, db: &'a Db, message: &RoomMessage) -> Result<Self, String> {
        let locale = locale_from_app(app);
        let stop = RoomStop::begin(&message.room_id);
        let room = db
            .read_ephemeral_room(&message.room_id)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| i18n::format(locale, "ephemeral.roomNotFound", &[("id", &message.room_id)]))?;
        let history = db
            .list_ephemeral_messages(&room.id, HISTORY_LIMIT)
            .map_err(|error| error.to_string())?;
        let team = app.try_state::<AgentRegistry>().and_then(|registry| registry.team().ok());
        let orchestration = db.orchestration().ok();
        let direct_provider = room.is_direct_provider();
        let mut member = first_member(&room, &message.text, team.as_ref(), orchestration.as_ref(), db);
        let mut command = None;
        if direct_provider {
            if let Some(provider) = app
                .try_state::<ProviderRegistry>()
                .and_then(|reg| reg.get(&member.agent_id).ok())
            {
                member.agent_name = provider.label;
                command = CommandInvocation::parse(&message.text)
                    .filter(|_| message.prompt.is_none() && provider.protocol.runs_commands());
            }
        }
        let user_text = message.prompt.clone().unwrap_or_else(|| message.text.clone());
        let mut turn = Self {
            turn_id: next_turn_id(),
            app,
            db,
            locale,
            cwd: working_dir(app, db, &room, message.cwd_override.as_deref()),
            cwd_override: message.cwd_override.clone(),
            room,
            team,
            member,
            direct_provider,
            request_text: user_text.clone(),
            user_text,
            command,
            stop,
            orchestration,
            history,
            prompt: String::new(),
            opening_prompt: None,
            last_message: None,
            title: None,
        };
        let session_owner = if turn.direct_provider {
            format!("provider:{}", turn.member.agent_id)
        } else {
            turn.member.agent_id.clone()
        };
        let resuming = has_ephemeral_session(&turn.room.id, &session_owner);
        turn.prompt = turn.first_prompt(resuming);
        turn.opening_prompt = resuming.then(|| turn.first_prompt(false));
        Ok(turn)
    }

    pub(super) fn project_id(&self) -> i64 {
        self.room.project_id.unwrap_or_default()
    }

    pub(super) async fn run(mut self, message: &RoomMessage) -> Result<EphemeralTurnResult, String> {
        let user_message = self.user_message(message)?;
        if !message.recorded {
            crate::orchestrator::ephemeral_decision::resolve_room_decisions_on_user_message(
                self.app,
                &self.app.state::<crate::state::AppState>(),
                &self.room.id,
                &message.text,
            );
        }
        if let Some(title) = name_from_request(self.app, self.db, &self.room.id, &message.text) {
            self.room.title = title.clone();
            self.title = Some(title);
        }
        let error = self.run_hops().await?;
        Ok(EphemeralTurnResult {
            turn_id: self.turn_id,
            user_message,
            assistant_message: self.last_message,
            error,
            room_title: self.title,
        })
    }

    // Devolve a falha do agente da vez, que a thread mostra sem perder o que já foi respondido.
    async fn run_hops(&mut self) -> Result<Option<String>, String> {
        if self.direct_provider {
            let request = self.request_for(self.member.clone(), true);
            let output = match run_ephemeral_turn(self.app, request).await {
                Ok(output) => output,
                Err(error) => return Ok(Some(error)),
            };
            if output.fallback_decision_opened {
                return Ok(None);
            }
            let mut reply = output.text.trim().to_string();
            if self.needs_title() {
                reply = self.name_room(&reply);
            }
            // Comandos como /compact terminam sem texto.
            if let Some(command) = self.command.as_ref().filter(|_| reply.trim().is_empty()) {
                reply = i18n::format(self.locale, "ephemeral.commandDone", &[("command", &command.name)]);
            }
            let speaker = self.member.agent_id.clone();
            self.post(&speaker, USER, reply.trim(), Some(&output))?;
            return Ok(None);
        }
        for hop in 0..MAX_DELEGATION_HOPS {
            let request = self.request_for(self.member.clone(), true);
            let output = match run_ephemeral_turn(self.app, request).await {
                Ok(output) => output,
                Err(error) => return Ok(Some(error)),
            };
            let approved = self.publish_reply(output, hop == 0).await?;
            if approved.items.is_empty() || hop + 1 == MAX_DELEGATION_HOPS {
                break;
            }
            if self.stop.is_stopped() {
                return Ok(Some(interrupted_message(self.app)));
            }
            match self.delegate(approved).await? {
                NextHop::Continue => {}
                NextHop::Finished if self.stop.is_stopped() => return Ok(Some(interrupted_message(self.app))),
                NextHop::Finished => break,
            }
        }
        Ok(None)
    }

    pub(super) fn request_for(&mut self, member: ResolvedMember, announces: bool) -> EphemeralTurnRequest {
        let roster_summary = (!self.direct_provider)
            .then(|| build_roster_summary(&self.room, self.team.as_ref(), &member.agent_id))
            .flatten();
        let flow_context = (!self.direct_provider).then(|| self.flow_anchor(&member.agent_id));
        EphemeralTurnRequest {
            room_id: self.room.id.clone(),
            project_id: self.room.project_id,
            member,
            direct_provider: self.direct_provider,
            command: self.command.clone(),
            has_history: !self.history.is_empty(),
            cwd: self.cwd.clone(),
            cwd_override: self.cwd_override.clone(),
            prompt: self.prompt.clone(),
            opening_prompt: self.opening_prompt.take(),
            user_text: self.request_text.clone(),
            room_instructions: self.room.instructions.clone(),
            flow_context,
            roster_summary,
            announces,
            stop: self.stop.clone(),
        }
    }

    fn flow_anchor(&self, agent_id: &str) -> String {
        build_flow_context_anchor(self.locale, &self.room, self.team.as_ref(), self.orchestration.as_ref(), agent_id)
    }

    fn needs_title(&self) -> bool {
        let first_request = self.history.iter().find(|message| message.from_agent == USER);
        let first_request = first_request.map_or(&self.user_text, |message| &message.text);
        self.history.iter().all(|message| message.from_agent == USER)
            && is_replaceable_title(&self.room.title, first_request)
    }

    fn first_prompt(&self, resuming: bool) -> String {
        if let Some(command) = &self.command {
            return command.text();
        }
        let anchor = if self.direct_provider {
            String::new()
        } else {
            self.flow_anchor(&self.member.agent_id)
        };
        let prompt = ThreadPrompt {
            locale: self.locale,
            flow_anchor: &anchor,
            history: &self.history,
            active_agent_id: &self.member.agent_id,
            text: &self.user_text,
            needs_auto_title: self.needs_title(),
        };
        if resuming { prompt.resumed() } else { prompt.opening() }
    }

    // Quem já tem sessão pode precisar recomeçar: a sessão nova recebe a conversa da thread antes do pedido.
    pub(super) fn delegated_opening(&self, agent_id: &str, history: &[EphemeralMessage], prompt: &str) -> Option<String> {
        has_ephemeral_session(&self.room.id, agent_id).then(|| history_block(self.locale, history) + prompt)
    }

    pub(super) fn current_history(&self) -> Result<Vec<EphemeralMessage>, String> {
        self.db.list_ephemeral_messages(&self.room.id, HISTORY_LIMIT).map_err(|error| error.to_string())
    }

    fn user_message(&self, message: &RoomMessage) -> Result<EphemeralMessage, String> {
        let recorded = message
            .recorded
            .then(|| self.history.iter().rev().find(|known| known.from_agent == USER).cloned())
            .flatten();
        if let Some(recorded) = recorded {
            return Ok(recorded);
        }
        let user_message = self
            .db
            .append_ephemeral_message(&self.room.id, USER, &self.member.agent_name, &message.text, None, None)
            .map_err(|error| error.to_string())?;
        let _ = self.app.emit(
            EPHEMERAL_USER_MESSAGE_EVENT,
            EphemeralUserMessageEvent {
                room_id: self.room.id.clone(),
                user_message: user_message.clone(),
            },
        );
        Ok(user_message)
    }

    // Grava e mostra a mensagem de um agente na thread.
    pub(super) fn post(
        &mut self,
        from: &str,
        to: &str,
        text: &str,
        output: Option<&EphemeralTurnOutput>,
    ) -> Result<(), String> {
        let activity = output
            .and_then(|out| out.activity.as_ref())
            .and_then(|activity| serde_json::to_string(activity).ok());
        let usage = output
            .and_then(|out| out.usage.as_ref())
            .and_then(|usage| serde_json::to_string(usage).ok());
        let message = self
            .db
            .append_ephemeral_message(&self.room.id, from, to, text, activity.as_deref(), usage.as_deref())
            .map_err(|error| error.to_string())?;
        self.db.clear_ephemeral_progress(&self.room.id).map_err(|error| error.to_string())?;
        emit_assistant_message(self.app, &self.room.id, message.clone());
        self.last_message = Some(message);
        Ok(())
    }

    async fn publish_reply(
        &mut self,
        mut output: EphemeralTurnOutput,
        first: bool,
    ) -> Result<ApprovedDelegations, String> {
        let mut reply = output.text.trim().to_string();
        if first && self.needs_title() {
            reply = self.name_room(&reply);
        }
        let approved = collect_approved_delegations(DelegationFilterArgs {
            app: self.app,
            provider_id: &output.provider_id,
            from_agent: &self.member.agent_id,
            clean_reply: reply,
            clean_text: &self.user_text,
            raw_mcp: std::mem::take(&mut output.delegations),
            team: self.team.as_ref(),
        })
        .await;
        let visible = approved.visible_reply.trim();
        if !visible.is_empty() || approved.items.is_empty() {
            let speaker = self.member.agent_id.clone();
            self.post(&speaker, USER, visible, Some(&output))?;
        }
        Ok(approved)
    }

    fn name_room(&mut self, reply: &str) -> String {
        let (extracted, clean) = extract_thread_title(reply);
        if let Some(title) = extracted.and_then(|title| apply_agent_title(self.app, self.db, &self.room.id, &title)) {
            self.title = Some(title);
        }
        clean
    }

    async fn delegate(&mut self, approved: ApprovedDelegations) -> Result<NextHop, String> {
        let ApprovedDelegations { mut items, wait_for_synthesis, .. } = approved;
        if items.len() == 1 && !wait_for_synthesis {
            let (target, request) = items.remove(0);
            return self.hand_over(&target, request);
        }
        let replies = self.run_parallel_delegations(items).await?;
        if !wait_for_synthesis || replies.is_empty() || self.stop.is_stopped() {
            return Ok(NextHop::Finished);
        }
        let history = self.current_history()?;
        let block = replies
            .iter()
            .map(|(name, text)| format!("### {name}\n{text}"))
            .collect::<Vec<_>>()
            .join("\n\n");
        self.prompt = i18n::format(self.locale, "ephemeral.synthesisPrompt", &[("replies", &block)]);
        self.opening_prompt = Some(history_block(self.locale, &history) + &self.prompt);
        Ok(NextHop::Continue)
    }

    fn hand_over(&mut self, target: &str, request: String) -> Result<NextHop, String> {
        let from = self.member.clone();
        let history = self.current_history()?;
        self.post(&from.agent_id, target, &request, None)?;
        self.member = resolve_member(target, &self.room, self.team.as_ref(), Some(self.db));
        self.prompt = delegated_prompt(self.locale, &from.agent_name, &request, &self.user_text);
        self.opening_prompt = self.delegated_opening(&self.member.agent_id, &history, &self.prompt);
        self.request_text = request;
        Ok(NextHop::Continue)
    }
}

pub(crate) fn emit_assistant_message(app: &AppHandle, room_id: &str, assistant_message: EphemeralMessage) {
    if assistant_message.to_agent == USER {
        crate::shell::flash_new_reply(app);
    }
    let _ = app.emit(
        EPHEMERAL_ASSISTANT_MESSAGE_EVENT,
        EphemeralAssistantMessageEvent { room_id: room_id.to_string(), assistant_message },
    );
}

// Mensagem de um agente para o usuário fora do turno dele: cartão ou recap que pertence à thread.
pub(crate) fn post_agent_message(app: &AppHandle, db: &Db, room_id: &str, agent: &Agent, text: &str) -> Result<(), DbError> {
    let message = db.append_ephemeral_message(room_id, agent.as_str(), USER, text, None, None)?;
    emit_assistant_message(app, room_id, message);
    Ok(())
}

// Sem menção explícita, o líder do flow da thread responde no lugar de outro membro técnico.
fn first_member(
    room: &EphemeralRoom,
    text: &str,
    team: Option<&Team>,
    orchestration: Option<&OrchestrationSnapshot>,
    db: &Db,
) -> ResolvedMember {
    let member = pick_initial_member(room, text, team, Some(db));
    if room.is_direct_provider() || text.contains('@') || member.agent_id.eq_ignore_ascii_case(Agent::ember().as_str()) {
        return member;
    }
    match_room_flow(room, orchestration)
        .and_then(|flow| flow.leader_id)
        .filter(|leader| room.members.iter().any(|m| m.agent_id.eq_ignore_ascii_case(leader)))
        .map_or(member, |leader| resolve_member(&leader, room, team, Some(db)))
}

fn working_dir(app: &AppHandle, db: &Db, room: &EphemeralRoom, chosen: Option<&str>) -> PathBuf {
    chosen
        .map(str::trim)
        .filter(|dir| !dir.is_empty())
        .map(PathBuf::from)
        .filter(|dir| dir.is_dir())
        .or_else(|| {
            let project = db.project(room.project_id?).ok()?;
            Some(PathBuf::from(project.path))
        })
        .unwrap_or_else(|| room_dir(app, &room.id))
}
