use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::claude::{ConsoleKind, ConsoleLine, ToolStatus, TurnActivity};
use crate::events::{AgentChildNode, VokiaEvent};
use crate::orchestrator::turn_plan::{next_turn_id, TurnPlan, TurnPlanSnapshot};
use crate::session_key::SessionKey;
use crate::state::AppState;

use super::emit::{emit, now_millis};
use super::ephemeral_segment::{live_partial_text, RoomSegment};
use super::error::FlowError;

const TURN_STARTED_TEXT: &str = "início do turno";
const TURN_PAUSED_TEXT: &str = "pausado: limite de uso atingido";
const TURN_DONE_TEXT: &str = "concluído";
const TURN_FAILED_PREFIX: &str = "falhou: ";
const BLOCK_SEPARATOR: &str = "\n\n";
const LIVE_ACTIVITY_EMIT_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct EphemeralActivityEvent {
    #[serde(flatten)]
    pub(super) speaker: RoomSpeaker,
    pub(super) activity: TurnActivity,
}

// Quem fala na thread: em ramos paralelos, vários agentes publicam atividade na mesma.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RoomSpeaker {
    pub(crate) room_id: String,
    pub(crate) agent_id: String,
    pub(crate) agent_name: String,
}

pub(crate) struct ConsoleSink<'a> {
    app: &'a AppHandle,
    key: SessionKey,
    item_id: Option<String>,
    room: Option<RoomSegment>,
    turn_id: String,
    acted: AtomicBool,
    last_plan: Mutex<Option<TurnPlan>>,
    last_activity: Mutex<Option<TurnActivity>>,
    last_activity_emit: Mutex<Option<Instant>>,
    partial_text: Mutex<String>,
}

impl<'a> ConsoleSink<'a> {
    pub(super) fn new(app: &'a AppHandle, key: SessionKey, item_id: Option<String>) -> Self {
        Self {
            app,
            key,
            item_id,
            room: None,
            turn_id: next_turn_id(),
            acted: AtomicBool::new(false),
            last_plan: Mutex::new(None),
            last_activity: Mutex::new(None),
            last_activity_emit: Mutex::new(None),
            partial_text: Mutex::new(String::new()),
        }
    }

    // O que acontece na thread só vai para ela: o console, o plano e a atividade do projeto são os do #geral, canais e cards.
    pub(super) fn for_room(app: &'a AppHandle, key: SessionKey, room: RoomSegment) -> Self {
        Self { room: Some(room), ..Self::new(app, key, None) }
    }

    pub(super) fn reset_acted(&self) {
        if let Some(room) = &self.room {
            room.reset();
        }
        self.acted.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = self.last_activity.lock() {
            *guard = None;
        }
        if let Ok(mut guard) = self.last_activity_emit.lock() {
            *guard = None;
        }
        if let Ok(mut guard) = self.partial_text.lock() {
            guard.clear();
        }
    }

    pub(super) fn has_acted(&self) -> bool {
        self.acted.load(Ordering::SeqCst)
    }

    pub(super) fn take_last_activity(&self) -> Option<TurnActivity> {
        self.last_activity
            .lock()
            .ok()
            .and_then(|mut guard| guard.take())
            .map(|mut activity| {
                activity.partial_text = None;
                activity
            })
    }

    // O console é auxiliar: falha ao registrar ou emitir não pode derrubar o turno do agente.
    pub(super) fn record(&self, line: ConsoleLine) {
        if matches!(line.kind, ConsoleKind::Text | ConsoleKind::Tool) {
            self.acted.store(true, Ordering::SeqCst);
        }
        let _ = self.try_record(line);
    }

    pub(super) fn reply_delta(&self, delta: &str) {
        if delta.is_empty() {
            return;
        }
        if let Some(room) = &self.room {
            room.text_delta(delta);
            return;
        }
        self.push_team_partial("", delta, false);
    }

    pub(super) fn reply_block(&self, block: &str) {
        let trimmed = block.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(room) = &self.room {
            room.text_block(trimmed);
            return;
        }
        self.push_team_partial(BLOCK_SEPARATOR, trimmed, true);
    }

    fn push_team_partial(&self, separator: &str, text: &str, flush_now: bool) {
        self.acted.store(true, Ordering::SeqCst);
        let (partial, first_visible) = {
            let mut buf = self
                .partial_text
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let had_visible = live_partial_text(&buf).is_some();
            if !buf.is_empty() {
                buf.push_str(separator);
            }
            buf.push_str(text);
            let partial = live_partial_text(&buf);
            let first = partial.is_some() && !had_visible;
            (partial, first)
        };
        let Some(partial) = partial else {
            return;
        };
        let activity = {
            let mut guard = self
                .last_activity
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            let mut next = guard.clone().unwrap_or_default();
            next.partial_text = Some(partial);
            *guard = Some(next.clone());
            next
        };
        let should_emit = if let Ok(mut last_emit) = self.last_activity_emit.lock() {
            let now = Instant::now();
            let due = last_emit
                .map_or(true, |prev| now.duration_since(prev) >= LIVE_ACTIVITY_EMIT_INTERVAL);
            if flush_now || first_visible || due {
                *last_emit = Some(now);
                true
            } else {
                false
            }
        } else {
            true
        };
        if should_emit {
            let _ = emit(
                self.app,
                VokiaEvent::AgentActivity {
                    agent: self.key.agent.clone(),
                    project_id: self.key.project_id,
                    activity,
                    item_id: self.item_id.clone(),
                },
            );
        }
    }

    // Na equipe é só visual; na thread o progresso vai ao banco para sobreviver a uma interrupção.
    // Aplica throttle de 100ms para evitar tempestade de IPC/clones durante streaming intenso.
    pub(super) fn live_activity(&self, activity: TurnActivity) {
        if !activity.tools.is_empty() {
            self.acted.store(true, Ordering::SeqCst);
        }
        if let Some(plan) = activity.plan.clone() {
            self.turn_plan(plan);
        }
        let activity = match &self.room {
            Some(room) => room.observe(activity),
            None => {
                let mut next = activity;
                if next.partial_text.is_none() {
                    let buf = self
                        .partial_text
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    next.partial_text = live_partial_text(&buf);
                }
                next
            }
        };
        let has_running_tool = activity
            .tools
            .iter()
            .any(|tool| matches!(tool.status, ToolStatus::Running));
        let should_emit = if let Ok(mut last_emit) = self.last_activity_emit.lock() {
            let now = Instant::now();
            let due = last_emit
                .map_or(true, |prev| now.duration_since(prev) >= LIVE_ACTIVITY_EMIT_INTERVAL);
            if due || !has_running_tool {
                *last_emit = Some(now);
                true
            } else {
                false
            }
        } else {
            true
        };
        if should_emit {
            if let Ok(mut guard) = self.last_activity.lock() {
                *guard = Some(activity.clone());
            }
            if let Some(room) = &self.room {
                room.emit(activity);
                return;
            }
            let _ = emit(
                self.app,
                VokiaEvent::AgentActivity {
                    agent: self.key.agent.clone(),
                    project_id: self.key.project_id,
                    activity,
                    item_id: self.item_id.clone(),
                },
            );
        } else if let Ok(mut guard) = self.last_activity.lock() {
            *guard = Some(activity);
        }
    }

    pub(super) fn children(&self, children: Vec<AgentChildNode>) {
        if self.room.is_some() {
            return;
        }
        let _ = emit(
            self.app,
            VokiaEvent::AgentChildren {
                agent: self.key.agent.clone(),
                project_id: Some(self.key.project_id),
                item_id: self.item_id.clone(),
                children,
            },
        );
    }

    // Publica e armazena em memória o plano vivo normalizado do turno, evitando reemissões idênticas.
    pub(super) fn turn_plan(&self, plan: TurnPlan) {
        let normalized = plan.normalize();
        if normalized.is_empty() || self.room.is_some() {
            return;
        }
        {
            let mut guard = self
                .last_plan
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if guard.as_ref() == Some(&normalized) {
                return;
            }
            *guard = Some(normalized.clone());
        }
        let updated_at = now_millis().unwrap_or(0);
        let snapshot = TurnPlanSnapshot {
            project_id: self.key.project_id,
            agent: self.key.agent.clone(),
            card_id: self.item_id.clone(),
            turn_id: self.turn_id.clone(),
            plan: normalized.clone(),
            updated_at,
            active: true,
        };
        self.app.state::<AppState>().turn_plans.upsert(snapshot);
        let _ = emit(
            self.app,
            VokiaEvent::TurnPlanUpdated {
                project_id: self.key.project_id,
                agent: self.key.agent.clone(),
                card_id: self.item_id.clone(),
                turn_id: self.turn_id.clone(),
                plan: normalized,
            },
        );
    }

    pub(super) fn session_key(&self) -> &SessionKey {
        &self.key
    }

    pub(super) fn provider_usage(&self, usage: crate::usage::ProviderPlanUsage) {
        if let Some(state) = self.app.try_state::<AppState>() {
            state.usage.record_provider_usage(usage.clone());
            let exhausted = state
                .usage
                .pause_threshold()
                .is_some_and(|threshold| usage.is_exhausted(threshold));
            if !exhausted {
                let released = state.usage.confirm_provider_renewed(&usage.provider_id, None);
                if !released.returns.is_empty() {
                    let mut overrides = state
                        .temporary_overrides
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner);
                    let mut changed = false;
                    for ret in released.returns {
                        let should_remove = overrides.get(&ret.agent).is_some_and(|ov| {
                            ov.reason == crate::orchestrator::fallback::OverrideReason::UsageLimit
                                && ov.original_cli == ret.original_provider_id
                        });
                        if should_remove {
                            overrides.remove(&ret.agent);
                            changed = true;
                        }
                    }
                    drop(overrides);
                    if changed {
                        crate::orchestrator::fallback::emit_overrides_changed(self.app, &state);
                    }
                }
            }
        }
        if let Some(state) = self.app.try_state::<AppState>() {
            super::economy::on_provider_usage(
                self.app,
                &state,
                &usage,
                &self.key.agent,
                self.key.project_id,
            );
        }
        let _ = emit(self.app, VokiaEvent::ProviderUsageUpdated { usage });
    }

    pub(super) fn started(&self) {
        self.record(ConsoleLine::new(ConsoleKind::Start, TURN_STARTED_TEXT));
    }

    pub(super) fn finished<T>(&self, result: &Result<T, FlowError>) {
        if let Some(room) = &self.room {
            room.close();
        }
        self.app.state::<AppState>().turn_plans.mark_turn_finished(
            self.key.project_id,
            &self.key.agent,
            &self.turn_id,
        );
        let line = match result {
            Ok(_) => ConsoleLine::new(ConsoleKind::Done, TURN_DONE_TEXT),
            Err(error)
                if error.is_limit() && super::runs::auto_pause_on_limit(self.app) =>
            {
                ConsoleLine::new(ConsoleKind::Text, TURN_PAUSED_TEXT)
            }
            Err(error) => {
                ConsoleLine::new(ConsoleKind::Failed, &format!("{TURN_FAILED_PREFIX}{error}"))
            }
        };
        self.record(line);
    }

    fn try_record(&self, line: ConsoleLine) -> Result<(), FlowError> {
        if self.room.is_some() {
            return Ok(());
        }
        let time = now_millis()?;
        let entry = self
            .app
            .state::<AppState>()
            .console
            .push(self.key.clone(), line, time);
        emit(
            self.app,
            VokiaEvent::ConsoleLine {
                agent: self.key.agent.clone(),
                project_id: self.key.project_id,
                seq: entry.seq,
                kind: entry.kind,
                text: entry.text,
                time: entry.time,
            },
        )
    }
}
