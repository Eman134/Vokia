use std::collections::BTreeMap;

use serde_json::Value as Json;

use super::usage::TokenCounts;
use crate::claude::{classify_provider_error, ClaudeError, Reply, TurnActivity, TurnUsage};
use crate::providers::ProviderConfig;

const UNKNOWN_ERROR: &str = "erro desconhecido no Antigravity";

#[cfg_attr(not(test), allow(dead_code))] // usado só nos testes
pub(crate) fn parse_stream_output(stdout: &[u8]) -> Result<Reply, ClaudeError> {
    parse_stream_output_with_provider(stdout, None, "")
}

pub(crate) fn parse_stream_output_with_provider(
    stdout: &[u8],
    provider: Option<&ProviderConfig>,
    model: &str,
) -> Result<Reply, ClaudeError> {
    let raw = String::from_utf8_lossy(stdout);
    let mut parse = StreamParse::new(provider, model);
    let values = raw
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter_map(|line| serde_json::from_str::<Json>(line).ok());
    for value in values {
        parse.ingest(&value)?;
    }
    Ok(parse.finish(&raw))
}

fn event_error(provider: Option<&ProviderConfig>, model: &str, message: &str) -> ClaudeError {
    let classified = provider.and_then(|provider| {
        classify_provider_error(
            &provider.id,
            model,
            message,
            &provider.rate_limit_patterns,
            &provider.model_unavailable_patterns,
        )
    });
    classified.unwrap_or_else(|| ClaudeError::Reported(message.to_string()))
}

fn extract_assistant_text(value: &Json) -> Option<String> {
    let content = value.get("message")?.get("content")?;
    if let Some(text) = content.as_str() {
        return Some(text.to_string());
    }
    let blocks = content.as_array()?;
    let parts: Vec<&str> = blocks
        .iter()
        .filter(|block| block.get("type").and_then(Json::as_str) == Some("text"))
        .filter_map(|block| block.get("text").and_then(Json::as_str))
        .collect();
    (!parts.is_empty()).then(|| parts.join(""))
}

fn non_empty_trimmed(value: Option<&Json>) -> Option<String> {
    value
        .and_then(Json::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

struct StreamParse<'a> {
    provider: Option<&'a ProviderConfig>,
    model: &'a str,
    result_text: Option<String>,
    assistant_chunks: Vec<String>,
    delta_text: String,
    saw_json: bool,
    assistant_model: Option<String>,
    usage: Option<TurnUsage>,
    session_id: Option<String>,
    // Uso de cada chamada deste turno, por (conversa, passo): o `result` acumula a conversa retomada inteira.
    steps: BTreeMap<(String, u64), TokenCounts>,
}

impl<'a> StreamParse<'a> {
    fn new(provider: Option<&'a ProviderConfig>, model: &'a str) -> Self {
        Self {
            provider,
            model,
            result_text: None,
            assistant_chunks: Vec::new(),
            delta_text: String::new(),
            saw_json: false,
            assistant_model: None,
            usage: None,
            session_id: None,
            steps: BTreeMap::new(),
        }
    }

    fn ingest(&mut self, value: &Json) -> Result<(), ClaudeError> {
        self.saw_json = true;
        self.capture_session_id(value);
        if let Some(event) = value.get("event").and_then(Json::as_str) {
            return self.on_event(event, value);
        }
        match value.get("type").and_then(Json::as_str) {
            Some("result") => self.on_type_result(value),
            Some("assistant") => {
                self.on_assistant(value);
                Ok(())
            }
            Some("error") => {
                let message = value["error"]["message"]
                    .as_str()
                    .or_else(|| value["message"].as_str())
                    .unwrap_or(UNKNOWN_ERROR);
                Err(self.error(message))
            }
            _ => Ok(()),
        }
    }

    fn error(&self, message: &str) -> ClaudeError {
        event_error(self.provider, self.model, message)
    }

    fn capture_session_id(&mut self, value: &Json) {
        if self.session_id.is_some() {
            return;
        }
        let candidate = value
            .get("conversation_id")
            .or_else(|| value.get("session_id"))
            .or_else(|| value.pointer("/result/conversation_id"))
            .or_else(|| value.pointer("/result/session_id"));
        self.session_id = non_empty_trimmed(candidate);
    }

    fn requested_model(&self) -> Option<String> {
        (!self.model.trim().is_empty()).then(|| self.model.to_string())
    }

    fn on_event(&mut self, event: &str, value: &Json) -> Result<(), ClaudeError> {
        match event {
            "step_update" => {
                let step = &value["step_update"];
                if step.get("step_type").and_then(Json::as_str) == Some("agent_response") {
                    if let Some(delta) = step.get("text_delta").and_then(Json::as_str) {
                        self.delta_text.push_str(delta);
                    }
                }
                self.record_step_usage(step);
                Ok(())
            }
            "result" => self.on_event_result(&value["result"]),
            _ => Ok(()),
        }
    }

    fn on_event_result(&mut self, result: &Json) -> Result<(), ClaudeError> {
        let status = result.get("status").and_then(Json::as_str).unwrap_or("");
        if status.eq_ignore_ascii_case("ERROR") {
            let message = result
                .get("error")
                .and_then(Json::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(UNKNOWN_ERROR);
            return Err(self.error(message));
        }
        if let Some(text) = result.get("response").and_then(Json::as_str) {
            if !text.trim().is_empty() {
                self.result_text = Some(text.trim_end().to_string());
            }
        }
        let context_tokens = self.context_tokens();
        let tokens = match self.steps.values().fold(TokenCounts::default(), TokenCounts::add) {
            turn if turn.any() => turn,
            _ => TokenCounts::from_event_result(result),
        };
        if tokens.any() {
            let model = self.requested_model();
            let cost = tokens.estimate_cost_usd(model.as_deref());
            self.usage = Some(TurnUsage {
                context_tokens,
                ..tokens.into_usage(self.provider, model, cost)
            });
        }
        Ok(())
    }

    fn record_step_usage(&mut self, step: &Json) {
        let tokens = TokenCounts::from_event_result(step);
        let Some(index) = step.get("step_index").and_then(Json::as_u64).filter(|_| tokens.any()) else {
            return;
        };
        let conversation = non_empty_trimmed(step.get("conversation_id")).unwrap_or_default();
        self.steps.insert((conversation, index), tokens);
    }

    // Subagentes reportam na própria conversa; só a principal diz o tamanho do contexto desta sessão.
    fn context_tokens(&self) -> Option<u64> {
        let main = self.session_id.clone().unwrap_or_default();
        self.steps
            .iter()
            .rev()
            .find(|((conversation, _), _)| *conversation == main)
            .map(|(_, tokens)| tokens.prompt_tokens())
    }

    fn on_type_result(&mut self, value: &Json) -> Result<(), ClaudeError> {
        let is_error = value
            .get("is_error")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        let text = value.get("result").and_then(Json::as_str).unwrap_or("");
        if is_error {
            return Err(self.error(if text.is_empty() { UNKNOWN_ERROR } else { text }));
        }
        if !text.is_empty() {
            self.result_text = Some(text.to_string());
        }
        let model = non_empty_trimmed(value.get("model"))
            .or_else(|| self.assistant_model.clone())
            .or_else(|| self.requested_model());
        let tokens = TokenCounts::from_type_result(value);
        let reported_cost = value
            .get("total_cost_usd")
            .or_else(|| value.get("cost_usd"))
            .and_then(Json::as_f64);
        let cost = reported_cost.or_else(|| tokens.estimate_cost_usd(model.as_deref()));
        if model.is_some() || tokens.any() || cost.is_some() {
            self.usage = Some(tokens.into_usage(self.provider, model, cost));
        }
        Ok(())
    }

    fn on_assistant(&mut self, value: &Json) {
        if let Some(model) = non_empty_trimmed(value.pointer("/message/model")) {
            self.assistant_model = Some(model);
        }
        if let Some(text) = extract_assistant_text(value).filter(|t| !t.trim().is_empty()) {
            self.assistant_chunks.push(text);
        }
    }

    fn finish(mut self, raw: &str) -> Reply {
        let text = if let Some(text) = self.result_text.take() {
            text
        } else if !self.assistant_chunks.is_empty() {
            self.assistant_chunks.join("\n\n")
        } else if !self.delta_text.trim().is_empty() {
            self.delta_text.trim_end().to_string()
        } else if !self.saw_json {
            raw.trim().to_string()
        } else {
            String::new()
        };
        if self.usage.is_none() && self.assistant_model.is_some() {
            self.usage = Some(TurnUsage {
                provider: self.provider.map(|p| p.id.clone()),
                model: self.assistant_model.take(),
                ..Default::default()
            });
        }
        Reply {
            text,
            limits: None,
            activity: TurnActivity::default(),
            usage: self.usage,
            session_id: self.session_id,
        }
    }
}
