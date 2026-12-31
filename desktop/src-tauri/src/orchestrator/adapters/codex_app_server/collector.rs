use std::collections::HashMap;
use std::time::Instant;

use serde_json::Value as Json;

use crate::claude::{ClaudeError, ConsoleKind, ConsoleLine, Reply, TurnActivity, TurnUsage};
use crate::orchestrator::turn_plan::{plan_from_codex_notification, TurnPlan};
use crate::providers::ProviderConfig;
use crate::usage::model::ProviderPlanUsage;
use crate::usage::readers::codex::parse_rate_limits_rpc_message;

use super::collector_items::{
    json_u64_any, tail_chars, COMMAND_OUTPUT_EMIT_INTERVAL, COMMAND_OUTPUT_TAIL_CHARS,
};
use super::errors::classify_app_server_error;
use super::rpc_methods::METHOD_RATE_LIMITS_UPDATED;

// ==========================================
// 4. Processador de eventos estruturados do turno
// ==========================================

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CumulativeTokenCheckpoint {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cached_input_tokens: u64,
    pub thought_tokens: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TurnCompletion {
    Completed,
    Interrupted,
    Failed(String),
}

pub struct TurnEventCallbacks<'a> {
    pub on_plan: &'a mut dyn FnMut(TurnPlan),
    pub on_activity: &'a mut dyn FnMut(TurnActivity),
    pub on_rate_limits: &'a mut dyn FnMut(ProviderPlanUsage),
    pub on_console: &'a mut dyn FnMut(ConsoleLine),
}

pub struct CodexTurnCollector {
    pub(super) provider_id: Option<String>,
    pub(super) model: String,
    pub(super) activity: TurnActivity,
    pub(super) last_event_at: Instant,
    pub(super) item_order: Vec<String>,
    pub(super) text_by_item: HashMap<String, String>,
    new_text: String,
    pub(super) completed_items: HashMap<String, bool>,
    pub(super) tool_indices: HashMap<String, usize>,
    pub(super) command_outputs: HashMap<String, String>,
    pub(super) last_output_emit_at: Option<Instant>,
    pub(super) open_background_commands: HashMap<String, bool>,
    pub(super) previous_checkpoint: CumulativeTokenCheckpoint,
    pub(super) latest_checkpoint: CumulativeTokenCheckpoint,
    pub(super) saw_total_usage: bool,
    pub(super) last_turn_usage: Option<TurnUsage>,
    pub(super) context_tokens: Option<u64>,
    pub(super) context_window: Option<u64>,
    pub latest_rate_limits: Option<ProviderPlanUsage>,
    pub completion: Option<TurnCompletion>,
}

impl CodexTurnCollector {
    pub fn new(
        provider: Option<&ProviderConfig>,
        model: &str,
        previous_checkpoint: CumulativeTokenCheckpoint,
    ) -> Self {
        Self {
            provider_id: provider.map(|p| p.id.clone()),
            model: model.to_string(),
            activity: TurnActivity::default(),
            last_event_at: Instant::now(),
            item_order: Vec::new(),
            text_by_item: HashMap::new(),
            new_text: String::new(),
            completed_items: HashMap::new(),
            tool_indices: HashMap::new(),
            command_outputs: HashMap::new(),
            last_output_emit_at: None,
            open_background_commands: HashMap::new(),
            previous_checkpoint,
            latest_checkpoint: previous_checkpoint,
            saw_total_usage: false,
            last_turn_usage: None,
            context_tokens: None,
            context_window: None,
            latest_rate_limits: None,
            completion: None,
        }
    }

    pub fn active_background_terminals(&self) -> u32 {
        self.open_background_commands
            .values()
            .filter(|active| **active)
            .count() as u32
    }

    pub fn process_notification(
        &mut self,
        msg: &Json,
        now_ms: u64,
        callbacks: &mut TurnEventCallbacks<'_>,
    ) {
        let now = Instant::now();
        let elapsed_ms = (now
            .saturating_duration_since(self.last_event_at)
            .as_millis() as u64)
            .max(100);
        self.last_event_at = now;

        // 1. Plano vivo (turn/plan/updated) -> alimenta 088
        if let Some(plan) = plan_from_codex_notification(msg) {
            if !plan.is_empty() {
                self.activity.plan = Some(plan.clone());
                (callbacks.on_plan)(plan);
                (callbacks.on_activity)(self.activity.clone());
            }
            return;
        }

        let Some(method) = msg.get("method").and_then(Json::as_str) else {
            return;
        };
        let params = msg.get("params").unwrap_or(&Json::Null);

        match method {
            METHOD_RATE_LIMITS_UPDATED => {
                if let Ok(Some(usage)) = parse_rate_limits_rpc_message(msg, now_ms) {
                    self.latest_rate_limits = Some(usage.clone());
                    (callbacks.on_rate_limits)(usage);
                }
            }
            "item/agentMessage/delta" => {
                let item_id = params
                    .get("itemId")
                    .or_else(|| params.get("item_id"))
                    .and_then(Json::as_str)
                    .unwrap_or("agent-msg-default");
                if let Some(delta) = params.get("delta").and_then(Json::as_str) {
                    if !self.text_by_item.contains_key(item_id) {
                        if !self.item_order.is_empty() {
                            self.new_text.push_str("\n\n");
                        }
                        self.item_order.push(item_id.to_string());
                    }
                    self.new_text.push_str(delta);
                    self.text_by_item
                        .entry(item_id.to_string())
                        .or_default()
                        .push_str(delta);
                }
            }
            "item/reasoning/summaryTextDelta" | "item/reasoning/textDelta" => {
                if let Some(delta) = params
                    .get("delta")
                    .and_then(Json::as_str)
                    .filter(|s| !s.is_empty())
                {
                    match &mut self.activity.thinking_text {
                        Some(existing) => existing.push_str(delta),
                        None => self.activity.thinking_text = Some(delta.to_string()),
                    }
                }
                self.activity.thinking_ms = Some(
                    self.activity
                        .thinking_ms
                        .unwrap_or(0)
                        .saturating_add(elapsed_ms),
                );
                self.activity.current_step_label = None;
                (callbacks.on_activity)(self.activity.clone());
            }
            "item/commandExecution/outputDelta" => {
                if let (Some(item_id), Some(delta)) = (
                    params
                        .get("itemId")
                        .or_else(|| params.get("item_id"))
                        .and_then(Json::as_str),
                    params.get("delta").and_then(Json::as_str),
                ) {
                    let entry = self.command_outputs.entry(item_id.to_string()).or_default();
                    entry.push_str(delta);
                    if entry.chars().count() > COMMAND_OUTPUT_TAIL_CHARS * 4 {
                        *entry = tail_chars(entry, COMMAND_OUTPUT_TAIL_CHARS * 2);
                    }
                    let tail = tail_chars(entry.trim(), COMMAND_OUTPUT_TAIL_CHARS);
                    if !tail.is_empty() {
                        if let Some(&idx) = self.tool_indices.get(item_id) {
                            if let Some(tool) = self.activity.tools.get_mut(idx) {
                                tool.result = Some(tail);
                            }
                        }
                        let should_emit = self
                            .last_output_emit_at
                            .is_none_or(|t| t.elapsed() >= COMMAND_OUTPUT_EMIT_INTERVAL);
                        if should_emit {
                            self.last_output_emit_at = Some(Instant::now());
                            (callbacks.on_activity)(self.activity.clone());
                        }
                    }
                }
            }
            "item/started" | "item/updated" => {
                if let Some(item) = params.get("item") {
                    self.handle_item_event(item, false, elapsed_ms, callbacks);
                }
            }
            "item/completed" => {
                if let Some(item) = params.get("item") {
                    self.handle_item_event(item, true, elapsed_ms, callbacks);
                }
            }
            "thread/tokenUsage/updated" => {
                self.handle_token_usage(params);
            }
            "turn/completed" => {
                let turn = params.get("turn").unwrap_or(params);
                let status = turn
                    .get("status")
                    .and_then(Json::as_str)
                    .unwrap_or("completed")
                    .to_ascii_lowercase();
                if status == "failed" {
                    let message = turn
                        .pointer("/error/message")
                        .or_else(|| turn.get("message"))
                        .or_else(|| params.pointer("/error/message"))
                        .and_then(Json::as_str)
                        .unwrap_or("erro desconhecido no Codex");
                    self.completion = Some(TurnCompletion::Failed(message.to_string()));
                } else if status == "interrupted" {
                    self.completion = Some(TurnCompletion::Interrupted);
                } else {
                    self.completion = Some(TurnCompletion::Completed);
                }
            }
            "error" => {
                let will_retry = params
                    .get("willRetry")
                    .or_else(|| params.get("will_retry"))
                    .and_then(Json::as_bool)
                    .unwrap_or(false);
                let message = params
                    .pointer("/error/message")
                    .or_else(|| params.get("message"))
                    .and_then(Json::as_str)
                    .unwrap_or("erro desconhecido no Codex");
                if will_retry {
                    (callbacks.on_console)(ConsoleLine::new(
                        ConsoleKind::Text,
                        &format!("Codex tentando novamente: {message}"),
                    ));
                } else {
                    self.completion = Some(TurnCompletion::Failed(message.to_string()));
                }
            }
            _ => {}
        }
    }

    // Trecho da resposta recebido desde a última chamada.
    pub(super) fn take_new_text(&mut self) -> Option<String> {
        (!self.new_text.is_empty()).then(|| std::mem::take(&mut self.new_text))
    }

    pub(super) fn record_completed_message(&mut self, item_id: String, text: String) {
        if !self.text_by_item.contains_key(&item_id) {
            if !self.item_order.is_empty() {
                self.new_text.push_str("\n\n");
            }
            self.new_text.push_str(&text);
            self.item_order.push(item_id.clone());
        }
        self.text_by_item.insert(item_id.clone(), text);
        self.completed_items.insert(item_id, true);
    }

    pub(super) fn handle_token_usage(&mut self, params: &Json) {
        let token_usage = params
            .get("tokenUsage")
            .or_else(|| params.get("token_usage"))
            .unwrap_or(params);

        if let Some(window) = token_usage
            .get("modelContextWindow")
            .or_else(|| token_usage.get("model_context_window"))
            .and_then(Json::as_u64)
            .filter(|&n| n > 0)
        {
            self.context_window = Some(window);
        }

        // `tokenUsage.last` reflete a ocupação atual da janela de contexto na última requisição do turno.
        let last = token_usage.get("last");
        if let Some(last_obj) = last {
            let last_input = json_u64_any(last_obj, &["inputTokens", "input_tokens"]);
            let last_output = json_u64_any(last_obj, &["outputTokens", "output_tokens"]);
            let last_total =
                json_u64_any(last_obj, &["totalTokens", "total_tokens"]).or_else(|| {
                    match (last_input, last_output) {
                        (Some(i), Some(o)) => Some(i.saturating_add(o)),
                        (Some(i), None) => Some(i),
                        _ => None,
                    }
                });
            if let Some(total) = last_total {
                self.context_tokens = Some(total);
            }
        }

        // Contabilização por delta contra o checkpoint cumulativo da thread para evitar dupla contagem.
        if let Some(total_obj) = token_usage.get("total") {
            let total_input =
                json_u64_any(total_obj, &["inputTokens", "input_tokens"]).unwrap_or(0);
            let total_output =
                json_u64_any(total_obj, &["outputTokens", "output_tokens"]).unwrap_or(0);
            let total_cached =
                json_u64_any(total_obj, &["cachedInputTokens", "cached_input_tokens"]).unwrap_or(0);
            let total_thought = json_u64_any(
                total_obj,
                &["reasoningOutputTokens", "reasoning_output_tokens"],
            )
            .unwrap_or(0);

            self.saw_total_usage = true;
            self.latest_checkpoint = CumulativeTokenCheckpoint {
                input_tokens: total_input,
                output_tokens: total_output,
                cached_input_tokens: total_cached,
                thought_tokens: total_thought,
            };
        } else if let Some(last_obj) = last {
            let input_tokens = json_u64_any(last_obj, &["inputTokens", "input_tokens"]);
            let output_tokens = json_u64_any(last_obj, &["outputTokens", "output_tokens"]);
            let cached_input_tokens =
                json_u64_any(last_obj, &["cachedInputTokens", "cached_input_tokens"]);
            let thought_tokens = json_u64_any(
                last_obj,
                &["reasoningOutputTokens", "reasoning_output_tokens"],
            );
            self.last_turn_usage = Some(TurnUsage {
                provider: self.provider_id.clone(),
                model: (!self.model.trim().is_empty()).then(|| self.model.clone()),
                input_tokens,
                output_tokens,
                cached_input_tokens,
                cache_write_tokens: None,
                thought_tokens,
                cost_usd: None,
                is_fallback: None,
                economy_mode: None,
                context_tokens: self.context_tokens,
                context_window: self.context_window,
                ..TurnUsage::default()
            }.without_overlap());
        }
    }

    pub fn into_reply(
        mut self,
        thread_id: String,
        provider: Option<&ProviderConfig>,
    ) -> Result<(Reply, CumulativeTokenCheckpoint), ClaudeError> {
        if let Some(TurnCompletion::Failed(message)) = self.completion {
            return Err(classify_app_server_error(&message, &self.model, provider));
        }

        let mut parts = Vec::new();
        for item_id in &self.item_order {
            if let Some(text) = self.text_by_item.get(item_id) {
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    parts.push(trimmed.to_string());
                }
            }
        }
        let text = parts.join("\n\n");

        if matches!(self.completion, Some(TurnCompletion::Interrupted)) && text.is_empty() {
            return Err(ClaudeError::Reported(
                "Turno interrompido no Codex.".to_string(),
            ));
        }

        let usage = if self.saw_total_usage {
            let d_in = self
                .latest_checkpoint
                .input_tokens
                .saturating_sub(self.previous_checkpoint.input_tokens);
            let d_out = self
                .latest_checkpoint
                .output_tokens
                .saturating_sub(self.previous_checkpoint.output_tokens);
            let d_cached = self
                .latest_checkpoint
                .cached_input_tokens
                .saturating_sub(self.previous_checkpoint.cached_input_tokens);
            let d_thought = self
                .latest_checkpoint
                .thought_tokens
                .saturating_sub(self.previous_checkpoint.thought_tokens);
            Some(TurnUsage {
                provider: self.provider_id.clone(),
                model: (!self.model.trim().is_empty()).then(|| self.model.clone()),
                input_tokens: Some(d_in),
                output_tokens: Some(d_out),
                cached_input_tokens: (d_cached > 0).then_some(d_cached),
                cache_write_tokens: None,
                thought_tokens: (d_thought > 0).then_some(d_thought),
                cost_usd: None,
                is_fallback: None,
                economy_mode: None,
                context_tokens: self.context_tokens,
                context_window: self.context_window,
                ..TurnUsage::default()
            }.without_overlap())
        } else {
            self.last_turn_usage.map(|mut u| {
                u.context_tokens = self.context_tokens;
                u.context_window = self.context_window;
                u
            })
        };

        self.activity.current_step_label = None;

        Ok((
            Reply {
                text,
                limits: None,
                activity: self.activity,
                usage,
                session_id: Some(thread_id),
            },
            self.latest_checkpoint,
        ))
    }
}
