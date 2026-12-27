use std::collections::HashMap;

use serde_json::Value as Json;

use super::stream::TurnUsage;

#[derive(Clone, Copy, Default)]
struct CallTokens {
    input: u64,
    cached: u64,
    cache_write: u64,
    output: u64,
}

impl CallTokens {
    fn of(usage: &Json) -> Self {
        let part = |key: &str| usage.get(key).and_then(Json::as_u64).unwrap_or(0);
        Self {
            input: part("input_tokens"),
            cached: part("cache_read_input_tokens"),
            cache_write: part("cache_creation_input_tokens"),
            output: part("output_tokens"),
        }
    }

    fn context(self) -> u64 {
        self.input + self.cached + self.cache_write
    }
}

// Soma o consumo durante o turno: num turno que cai ou é parado a CLI não envia o total.
#[derive(Default)]
pub(super) struct TurnMeter {
    model: Option<String>,
    calls: HashMap<String, CallTokens>,
    context_tokens: Option<u64>,
    tool_output_bytes: u64,
    cost_usd: Option<f64>,
}

impl TurnMeter {
    pub(super) fn push_line(&mut self, line: &[u8]) {
        let Ok(value) = serde_json::from_slice::<Json>(line) else {
            return;
        };
        match value.get("type").and_then(Json::as_str) {
            Some("assistant") => self.add_call(&value),
            Some("user") => self.tool_output_bytes += tool_result_bytes(&value),
            _ => {}
        }
    }

    // A CLI repete a mesma mensagem a cada bloco de conteúdo; só a última contagem de cada id vale.
    fn add_call(&mut self, line: &Json) {
        let Some(message) = line.get("message") else {
            return;
        };
        let (Some(id), Some(usage)) = (message.get("id").and_then(Json::as_str), message.get("usage")) else {
            return;
        };
        let tokens = CallTokens::of(usage);
        self.calls.insert(id.to_string(), tokens);
        if line.get("parent_tool_use_id").is_none_or(Json::is_null) {
            self.context_tokens = Some(tokens.context());
            self.model = message.get("model").and_then(Json::as_str).map(str::to_string);
        }
    }

    pub(super) fn set_cost(&mut self, cost_usd: Option<f64>) {
        self.cost_usd = cost_usd;
    }

    pub(super) fn stamp(&self, usage: &mut TurnUsage) {
        usage.api_calls = Some(self.calls.len() as u64);
        usage.tool_output_bytes = Some(self.tool_output_bytes);
    }

    pub(super) fn partial(&self) -> Option<TurnUsage> {
        if self.calls.is_empty() {
            return None;
        }
        let total = |part: fn(&CallTokens) -> u64| Some(self.calls.values().map(part).sum());
        let mut usage = TurnUsage {
            provider: Some("claude".to_string()),
            model: self.model.clone(),
            input_tokens: total(|call| call.input),
            output_tokens: total(|call| call.output),
            cached_input_tokens: total(|call| call.cached),
            cache_write_tokens: total(|call| call.cache_write),
            context_tokens: self.context_tokens,
            cost_usd: self.cost_usd,
            ..TurnUsage::default()
        };
        self.stamp(&mut usage);
        Some(usage)
    }
}

fn tool_result_bytes(line: &Json) -> u64 {
    let blocks = line.pointer("/message/content").and_then(Json::as_array);
    blocks
        .into_iter()
        .flatten()
        .filter(|block| block.get("type").and_then(Json::as_str) == Some("tool_result"))
        .map(|block| match block.get("content") {
            Some(Json::String(text)) => text.len() as u64,
            Some(Json::Array(parts)) => parts.iter().filter_map(|part| part.get("text")?.as_str()).map(|text| text.len() as u64).sum(),
            _ => 0,
        })
        .sum()
}

#[cfg(test)]
#[path = "../../tests/turn_meter_tests.rs"]
mod tests;
