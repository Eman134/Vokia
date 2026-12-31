use serde::{Deserialize, Serialize};
use serde_json::Value as Json;

use super::activity::TurnActivity;
use super::error::ClaudeError;

const RESULT_KIND: &str = "result";
const ASSISTANT_KIND: &str = "assistant";
const RATE_LIMIT_KIND: &str = "rate_limit_event";
const REJECTED_STATUS: &str = "rejected";
const USAGE_LIMIT_ERROR: &str = "usage_limit_reached";
const USAGE_LIMIT_STATUS: u16 = 429;
const MAX_TURNS_SUBTYPE: &str = "error_max_turns";
const MAX_TURNS_MESSAGE: &str = "a CLI claude atingiu o limite de turnos antes de produzir o texto final; peça de novo ou divida a tarefa em partes menores";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnUsage {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub output_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cached_input_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cache_write_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thought_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    #[serde(default, rename = "isFallback", skip_serializing_if = "Option::is_none")]
    pub is_fallback: Option<bool>,
    // O modo Econômico estava ativo quando o modelo do turno foi escolhido.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub economy_mode: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_tokens: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_calls: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_output_bytes: Option<u64>,
    // Tokens da sessão anterior quando este turno recomeçou numa sessão nova com o histórico.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub compacted_from: Option<u64>,
    // Limite de aviso que o turno ultrapassou, quando ultrapassou.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over_limit: Option<u64>,
}

impl TurnUsage {
    pub(crate) fn total_tokens(&self) -> u64 {
        [self.input_tokens, self.cached_input_tokens, self.cache_write_tokens, self.output_tokens, self.thought_tokens]
            .into_iter()
            .flatten()
            .sum()
    }

    // A OpenAI conta o cache dentro da entrada e o raciocínio dentro da saída; aqui cada token entra uma vez só.
    pub(crate) fn without_overlap(mut self) -> Self {
        self.input_tokens = subtract(self.input_tokens, self.cached_input_tokens);
        self.without_thought_in_output()
    }

    pub(crate) fn without_thought_in_output(mut self) -> Self {
        self.output_tokens = subtract(self.output_tokens, self.thought_tokens);
        self
    }
}

fn subtract(total: Option<u64>, part: Option<u64>) -> Option<u64> {
    total.map(|n| n.saturating_sub(part.unwrap_or(0)))
}

pub struct Reply {
    pub text: String,
    pub limits: Option<RateLimits>,
    pub activity: TurnActivity,
    pub usage: Option<TurnUsage>,
    pub session_id: Option<String>,
}

#[derive(Clone, Copy, Debug)]
pub struct RateLimits {
    pub five_hour: LimitWindow,
    pub seven_day: LimitWindow,
}

#[derive(Clone, Copy, Debug)]
pub struct LimitWindow {
    pub utilization: f64,
    pub resets_at: u64,
    pub rejected: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LimitName {
    FiveHour,
    SevenDay,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UsageLimit {
    pub window: LimitName,
    pub resets_at: u64,
}

impl RateLimits {
    fn exhausted(self) -> Option<UsageLimit> {
        [
            (LimitName::FiveHour, self.five_hour),
            (LimitName::SevenDay, self.seven_day),
        ]
        .into_iter()
        .find(|(_, window)| window.rejected)
        .map(|(window, limit)| UsageLimit {
            window,
            resets_at: limit.resets_at,
        })
    }
}

#[derive(Deserialize)]
struct StreamLine {
    #[serde(rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct RateLimitLine {
    rate_limit_info: RateLimitInfo,
}

#[derive(Deserialize)]
struct RateLimitInfo {
    #[serde(rename = "unifiedWindows")]
    unified_windows: UnifiedWindows,
}

#[derive(Deserialize)]
struct UnifiedWindows {
    five_hour: WindowInfo,
    seven_day: WindowInfo,
}

#[derive(Deserialize)]
struct WindowInfo {
    utilization: f64,
    #[serde(rename = "resetsAt")]
    resets_at: u64,
    #[serde(default)]
    status: String,
}

impl From<UnifiedWindows> for RateLimits {
    fn from(windows: UnifiedWindows) -> Self {
        Self {
            five_hour: windows.five_hour.into(),
            seven_day: windows.seven_day.into(),
        }
    }
}

impl From<WindowInfo> for LimitWindow {
    fn from(window: WindowInfo) -> Self {
        Self {
            utilization: window.utilization,
            resets_at: window.resets_at,
            rejected: window.status == REJECTED_STATUS,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct CliResponse {
    #[serde(default)]
    result: String,
    #[serde(default)]
    subtype: String,
    #[serde(default)]
    pub(super) session_id: String,
    is_error: bool,
    #[serde(default)]
    api_error_status: Option<u16>,
    #[serde(default)]
    api_error: Option<Json>,
    #[serde(default)]
    total_cost_usd: Option<f64>,
    #[serde(default)]
    cost_usd: Option<f64>,
    #[serde(default)]
    usage: Option<Json>,
    #[serde(default, rename = "modelUsage")]
    model_usage: Option<Json>,
    #[serde(skip)]
    assistant_model: Option<String>,
    // Entrada da última chamada do turno (não a soma do turno): é o que ocupa a janela de contexto agora.
    #[serde(skip)]
    assistant_context_tokens: Option<u64>,
}

impl CliResponse {
    fn is_usage_limit(&self) -> bool {
        self.api_error_status == Some(USAGE_LIMIT_STATUS)
            || self.api_error.as_ref().and_then(Json::as_str) == Some(USAGE_LIMIT_ERROR)
    }

    pub(super) fn reported_cost(&self) -> Option<f64> {
        self.total_cost_usd.or(self.cost_usd)
    }

    fn extract_usage(&self) -> Option<TurnUsage> {
        let model = self
            .main_model_usage()
            .map(|(model, _)| model.clone())
            .or_else(|| self.assistant_model.clone());
        let input_tokens = self
            .usage
            .as_ref()
            .and_then(|u| u.get("input_tokens"))
            .and_then(Json::as_u64);
        let output_tokens = self
            .usage
            .as_ref()
            .and_then(|u| u.get("output_tokens"))
            .and_then(Json::as_u64);
        let cached_input_tokens = self
            .usage
            .as_ref()
            .and_then(|u| u.get("cache_read_input_tokens"))
            .and_then(Json::as_u64);
        let cache_write_tokens = self
            .usage
            .as_ref()
            .and_then(|u| u.get("cache_creation_input_tokens"))
            .and_then(Json::as_u64);
        let cost_usd = self.reported_cost();

        if model.is_none()
            && input_tokens.is_none()
            && output_tokens.is_none()
            && cached_input_tokens.is_none()
            && cache_write_tokens.is_none()
            && cost_usd.is_none()
        {
            return None;
        }
        Some(TurnUsage {
            provider: Some("claude".to_string()),
            model,
            input_tokens,
            output_tokens,
            cached_input_tokens,
            cache_write_tokens,
            thought_tokens: None,
            cost_usd,
            is_fallback: None,
            economy_mode: None,
            context_tokens: self.assistant_context_tokens,
            context_window: self.context_window(),
            ..Default::default()
        })
    }

    // `modelUsage` também lista os modelos dos subagentes; o do turno é o que respondeu na conversa principal.
    fn main_model_usage(&self) -> Option<(&String, &Json)> {
        let by_model = self.model_usage.as_ref().and_then(Json::as_object)?;
        self.assistant_model
            .as_deref()
            .and_then(|main| by_model.iter().find(|(model, _)| model.split('[').next() == Some(main)))
            .or_else(|| by_model.iter().next())
    }

    fn context_window(&self) -> Option<u64> {
        self.main_model_usage()
            .and_then(|(_, usage)| usage.get("contextWindow"))
            .and_then(Json::as_u64)
    }
}

impl CliResponse {
    pub(super) fn failed(&self) -> bool {
        self.is_error
    }

    // Dois turnos do mesmo pedido: o segundo manda no desfecho e no custo, e o texto do primeiro não se perde.
    pub(super) fn followed_by(self, mut next: Self) -> Self {
        if !next.is_error && !self.result.is_empty() {
            next.result = format!("{}\n\n{}", self.result, next.result).trim_end().to_string();
        }
        next
    }
}

pub(super) fn into_reply(
    response: CliResponse,
    limits: Option<RateLimits>,
) -> Result<Reply, ClaudeError> {
    if response.is_error && response.is_usage_limit() {
        if let Some(limit) = limits.and_then(RateLimits::exhausted) {
            return Err(ClaudeError::UsageLimit(limit));
        }
        return Err(ClaudeError::LimitExhausted);
    }
    if response.is_error {
        let message = if !response.result.is_empty() {
            response.result
        } else if response.subtype == MAX_TURNS_SUBTYPE {
            MAX_TURNS_MESSAGE.to_string()
        } else {
            format!("sem texto (subtype: {})", response.subtype)
        };
        return Err(ClaudeError::Reported(message));
    }
    let usage = response.extract_usage();
    let session_id = (!response.session_id.trim().is_empty()).then_some(response.session_id);
    Ok(Reply {
        text: response.result,
        limits,
        activity: TurnActivity::default(),
        usage,
        session_id,
    })
}

#[derive(Default)]
pub(super) struct StreamAccumulator {
    response: Option<CliResponse>,
    limits: Option<RateLimits>,
    assistant_model: Option<String>,
    assistant_context_tokens: Option<u64>,
}

impl StreamAccumulator {
    pub(super) fn push_line(&mut self, line: &[u8]) -> Result<bool, ClaudeError> {
        if line.iter().all(u8::is_ascii_whitespace) {
            return Ok(false);
        }
        let stream_line: StreamLine =
            serde_json::from_slice(line).map_err(ClaudeError::InvalidJson)?;
        match stream_line.kind.as_str() {
            RESULT_KIND => {
                self.response =
                    Some(serde_json::from_slice(line).map_err(ClaudeError::InvalidJson)?);
                return Ok(true);
            }
            ASSISTANT_KIND => {
                let main_line = serde_json::from_slice::<Json>(line)
                    .ok()
                    .filter(|value| value.get("parent_tool_use_id").is_none_or(Json::is_null));
                if let Some(value) = main_line {
                    if let Some(model) = value
                        .pointer("/message/model")
                        .and_then(Json::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                    {
                        self.assistant_model = Some(model.to_string());
                    }
                    if let Some(tokens) = context_tokens_of(&value) {
                        self.assistant_context_tokens = Some(tokens);
                    }
                }
            }
            // Um formato novo de limite não pode derrubar a conversa: a linha é ignorada.
            RATE_LIMIT_KIND => {
                if let Ok(rate_limit_line) = serde_json::from_slice::<RateLimitLine>(line) {
                    self.limits = Some(rate_limit_line.rate_limit_info.unified_windows.into());
                }
            }
            _ => {}
        }
        Ok(false)
    }

    pub(super) fn finish(self) -> Result<(CliResponse, Option<RateLimits>), ClaudeError> {
        let mut response = self.response.ok_or(ClaudeError::MissingResult)?;
        if response.assistant_model.is_none() {
            response.assistant_model = self.assistant_model;
        }
        response.assistant_context_tokens = self.assistant_context_tokens;
        Ok((response, self.limits))
    }
}

fn context_tokens_of(assistant_line: &Json) -> Option<u64> {
    let usage = assistant_line.pointer("/message/usage")?;
    let part = |key: &str| usage.get(key).and_then(Json::as_u64).unwrap_or(0);
    let total = part("input_tokens") + part("cache_read_input_tokens") + part("cache_creation_input_tokens");
    (total > 0).then_some(total)
}

pub(super) fn parse_stream(
    stdout: &[u8],
) -> Result<(CliResponse, Option<RateLimits>), ClaudeError> {
    let mut accumulator = StreamAccumulator::default();
    for line in stdout.split(|byte| *byte == b'\n') {
        accumulator.push_line(line)?;
    }
    accumulator.finish()
}

#[cfg(test)]
#[path = "../../tests/stream_tests.rs"]
mod tests;
