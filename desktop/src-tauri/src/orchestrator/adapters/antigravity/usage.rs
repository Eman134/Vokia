use serde_json::Value as Json;

use crate::claude::TurnUsage;
use crate::providers::ProviderConfig;

const THOUGHT_POINTERS: [&str; 5] = [
    "/usage/thinking_tokens",
    "/usage/thought_tokens",
    "/usage/thoughts_tokens",
    "/usage/thoughtsTokenCount",
    "/usage/reasoning_tokens",
];

fn first_u64(value: &Json, pointers: &[&str]) -> Option<u64> {
    pointers
        .iter()
        .find_map(|pointer| value.pointer(pointer))
        .and_then(Json::as_u64)
}

#[derive(Default)]
pub(super) struct TokenCounts {
    input: Option<u64>,
    output: Option<u64>,
    cached_input: Option<u64>,
    cache_write: Option<u64>,
    thought: Option<u64>,
}

impl TokenCounts {
    pub(super) fn from_event_result(result: &Json) -> Self {
        let thought = first_u64(result, &THOUGHT_POINTERS);
        Self {
            input: first_u64(result, &["/usage/input_tokens"]),
            // O agy conta o raciocínio dentro da saída.
            output: first_u64(result, &["/usage/output_tokens"])
                .map(|output| output.saturating_sub(thought.unwrap_or(0))),
            cached_input: first_u64(
                result,
                &["/usage/cache_read_tokens", "/usage/cache_read_input_tokens"],
            ),
            cache_write: first_u64(
                result,
                &[
                    "/usage/cache_write_tokens",
                    "/usage/cache_creation_input_tokens",
                ],
            ),
            thought,
        }
    }

    pub(super) fn from_type_result(value: &Json) -> Self {
        Self {
            input: first_u64(value, &["/usage/input_tokens", "/usage/promptTokenCount"]),
            output: first_u64(
                value,
                &["/usage/output_tokens", "/usage/candidatesTokenCount"],
            ),
            cached_input: first_u64(
                value,
                &[
                    "/usage/cache_read_input_tokens",
                    "/usage/cachedContentTokenCount",
                ],
            ),
            cache_write: first_u64(
                value,
                &[
                    "/usage/cache_write_tokens",
                    "/usage/cache_creation_input_tokens",
                ],
            ),
            thought: first_u64(value, &THOUGHT_POINTERS),
        }
    }

    pub(super) fn add(mut self, other: &Self) -> Self {
        let sum = |a: Option<u64>, b: Option<u64>| a.into_iter().chain(b).reduce(u64::saturating_add);
        self.input = sum(self.input, other.input);
        self.output = sum(self.output, other.output);
        self.cached_input = sum(self.cached_input, other.cached_input);
        self.cache_write = sum(self.cache_write, other.cache_write);
        self.thought = sum(self.thought, other.thought);
        self
    }

    // Tudo que o modelo leu numa chamada, com ou sem cache.
    pub(super) fn prompt_tokens(&self) -> u64 {
        [self.input, self.cached_input, self.cache_write]
            .into_iter()
            .flatten()
            .fold(0, u64::saturating_add)
    }

    pub(super) fn any(&self) -> bool {
        [
            self.input,
            self.output,
            self.cached_input,
            self.cache_write,
            self.thought,
        ]
        .iter()
        .any(Option::is_some)
    }

    pub(super) fn into_usage(
        self,
        provider: Option<&ProviderConfig>,
        model: Option<String>,
        cost_usd: Option<f64>,
    ) -> TurnUsage {
        TurnUsage {
            provider: provider.map(|p| p.id.clone()),
            model,
            input_tokens: self.input,
            output_tokens: self.output,
            cached_input_tokens: self.cached_input,
            cache_write_tokens: self.cache_write,
            thought_tokens: self.thought,
            cost_usd,
            is_fallback: None,
            economy_mode: None,
            ..Default::default()
        }
    }
}
