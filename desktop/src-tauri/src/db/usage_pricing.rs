mod rates;

use rates::Rates;

pub const PRICING_VERSION: &str = "2026-12-27";
pub const CLAUDE_CLI_PROVIDER: &str = "claude";

const TOKENS_PER_MILLION: f64 = 1_000_000.0;

// Contagens sem sobreposição: entrada não inclui cache e saída não inclui raciocínio.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TokenCounts {
    pub input_tokens: u64,
    pub cached_input_tokens: u64,
    pub cache_write_tokens: u64,
    pub output_tokens: u64,
    pub thought_tokens: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PriceQuery<'a> {
    pub provider: &'a str,
    pub model: &'a str,
    pub tokens: TokenCounts,
    // O adicional de contexto longo vale por requisição, e `tokens` soma todas as do turno.
    pub request_prompt_tokens: Option<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PriceEstimate {
    pub cost_usd: f64,
    pub price_basis: String,
    pub is_long_context: bool,
    pub cache_savings_usd: f64,
    pub light_tier_savings_usd: f64,
}

impl PriceQuery<'_> {
    fn cost_at(&self, rates: Rates) -> f64 {
        let tokens = self.tokens;
        // A CLI do Claude grava o cache com validade de 1 hora, que tem preço próprio.
        let cache_write =
            if self.provider == CLAUDE_CLI_PROVIDER { rates.cache_write_1h } else { rates.cache_write };
        let output = tokens.output_tokens.saturating_add(tokens.thought_tokens);
        (tokens.input_tokens as f64 * rates.input
            + tokens.cached_input_tokens as f64 * rates.cache_read
            + tokens.cache_write_tokens as f64 * cache_write
            + output as f64 * rates.output)
            / TOKENS_PER_MILLION
    }

    /// Custo equivalente ao da API; modelo fora da tabela retorna `None`, nunca zero.
    pub fn estimate(&self) -> Option<PriceEstimate> {
        let price = rates::price_of(self.model)?;
        let long_rates = self.request_prompt_tokens.and_then(|prompt| price.long_rates(prompt));
        let is_long_context = long_rates.is_some();
        let rates = long_rates.unwrap_or(price.standard);
        let cost_usd = self.cost_at(rates);
        let cache_savings_usd = self.tokens.cached_input_tokens as f64 * (rates.input - rates.cache_read).max(0.0)
            / TOKENS_PER_MILLION;
        let light_tier_savings_usd =
            price.baseline.map_or(0.0, |baseline| (self.cost_at(baseline) - cost_usd).max(0.0));
        let tier = if is_long_context { "long-context" } else { "standard" };
        Some(PriceEstimate {
            cost_usd,
            price_basis: format!("api-table@{PRICING_VERSION}:{tier}"),
            is_long_context,
            cache_savings_usd,
            light_tier_savings_usd,
        })
    }
}
