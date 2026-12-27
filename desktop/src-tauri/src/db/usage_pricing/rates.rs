// Preços por milhão de tokens das tabelas públicas dos provedores, por versão exata do modelo.

#[derive(Clone, Copy, Debug)]
pub(super) struct Rates {
    pub(super) input: f64,
    pub(super) cache_read: f64,
    pub(super) cache_write: f64,
    pub(super) cache_write_1h: f64,
    pub(super) output: f64,
}

impl Rates {
    const fn claude(input: f64, cache_read: f64, output: f64) -> Self {
        Self { input, cache_read, cache_write: input * 1.25, cache_write_1h: input * 2.0, output }
    }

    const fn flat_write(input: f64, cache_read: f64, output: f64) -> Self {
        Self { input, cache_read, cache_write: input, cache_write_1h: input, output }
    }

    const fn paid_write(input: f64, cache_read: f64, output: f64) -> Self {
        Self { input, cache_read, cache_write: input * 1.25, cache_write_1h: input * 1.25, output }
    }

    fn scaled(self, input_factor: f64, output_factor: f64) -> Self {
        Self {
            input: self.input * input_factor,
            cache_read: self.cache_read * input_factor,
            cache_write: self.cache_write * input_factor,
            cache_write_1h: self.cache_write_1h * input_factor,
            output: self.output * output_factor,
        }
    }
}

#[derive(Clone, Copy, Debug)]
struct LongContext {
    threshold: u64,
    input_factor: f64,
    output_factor: f64,
}

const OVER_100K: LongContext = LongContext { threshold: 100_000, input_factor: 5.0, output_factor: 5.0 };
const OVER_200K: LongContext = LongContext { threshold: 200_000, input_factor: 2.0, output_factor: 1.5 };
const OVER_272K: LongContext = LongContext { threshold: 272_000, input_factor: 2.0, output_factor: 1.5 };

#[derive(Clone, Copy, Debug)]
pub(super) struct ModelPrice {
    models: &'static [&'static str],
    pub(super) standard: Rates,
    long_context: Option<LongContext>,
    // Modelo principal da mesma geração, para medir a economia de usar o leve.
    pub(super) baseline: Option<Rates>,
}

impl ModelPrice {
    const fn new(models: &'static [&'static str], standard: Rates) -> Self {
        Self { models, standard, long_context: None, baseline: None }
    }

    const fn long(mut self, long_context: LongContext) -> Self {
        self.long_context = Some(long_context);
        self
    }

    const fn light(mut self, baseline: Rates) -> Self {
        self.baseline = Some(baseline);
        self
    }

    pub(super) fn long_rates(&self, prompt_tokens: u64) -> Option<Rates> {
        self.long_context
            .filter(|tier| prompt_tokens > tier.threshold)
            .map(|tier| self.standard.scaled(tier.input_factor, tier.output_factor))
    }
}

const SONNET_5_5: Rates = Rates::claude(2.0, 0.10, 10.0);
const SONNET_4: Rates = Rates::claude(3.0, 0.30, 15.0);
const GPT_5: Rates = Rates::flat_write(1.25, 0.125, 10.0);
const GPT_5_4: Rates = Rates::flat_write(2.5, 0.25, 15.0);
const GPT_5_6_SOL: Rates = Rates::paid_write(5.0, 0.5, 30.0);
const GPT_6_SOL: Rates = Rates::paid_write(2.0, 0.2, 10.0);
const GPT_4_1: Rates = Rates::flat_write(2.0, 0.5, 8.0);
const GPT_4O: Rates = Rates::flat_write(2.5, 1.25, 10.0);
const O3: Rates = Rates::flat_write(2.0, 0.5, 8.0);
const GEMINI_2_5_PRO: Rates = Rates::flat_write(1.25, 0.125, 10.0);
const GEMINI_3_1_PRO: Rates = Rates::flat_write(2.0, 0.2, 12.0);

const PRICES: &[ModelPrice] = &[
    ModelPrice::new(&["claude-fable-5-2"], Rates::claude(8.0, 0.20, 40.0)),
    ModelPrice::new(&["claude-fable-5-1", "claude-mythos-5-1"], Rates::claude(10.0, 0.25, 50.0)),
    ModelPrice::new(&["claude-fable-5", "claude-mythos-5"], Rates::claude(10.0, 1.0, 50.0)),
    ModelPrice::new(&["claude-opus-5-6", "claude-opus-5-5"], Rates::claude(4.0, 0.20, 20.0)),
    ModelPrice::new(
        &["claude-opus-5", "claude-opus-4-8", "claude-opus-4-7", "claude-opus-4-6", "claude-opus-4-5"],
        Rates::claude(5.0, 0.50, 25.0),
    ),
    ModelPrice::new(&["claude-opus-4-1", "claude-opus-4"], Rates::claude(15.0, 1.50, 75.0)),
    ModelPrice::new(&["claude-sonnet-5-6", "claude-sonnet-5-5"], SONNET_5_5),
    ModelPrice::new(&["claude-sonnet-5"], Rates::claude(2.0, 0.20, 10.0)),
    ModelPrice::new(&["claude-sonnet-4-6"], SONNET_4),
    ModelPrice::new(&["claude-sonnet-4-5", "claude-sonnet-4"], SONNET_4).long(OVER_200K),
    ModelPrice::new(&["claude-haiku-5-5"], Rates::claude(0.10, 0.01, 0.50)).long(OVER_100K).light(SONNET_5_5),
    ModelPrice::new(&["claude-haiku-4-5"], Rates::claude(1.0, 0.10, 5.0)).light(SONNET_4),
    ModelPrice::new(&["gpt-6.3-astra", "gpt-6.2-astra"], Rates::paid_write(8.0, 0.4, 40.0)).long(OVER_272K),
    ModelPrice::new(&["gpt-6.2-sol", "gpt-6.1-sol"], Rates::paid_write(2.0, 0.1, 10.0)).long(OVER_272K),
    ModelPrice::new(&["gpt-6.1-terra"], Rates::paid_write(1.0, 0.05, 5.0)).long(OVER_272K),
    ModelPrice::new(&["gpt-6-astra"], Rates::paid_write(10.0, 1.0, 50.0)).long(OVER_272K),
    ModelPrice::new(&["gpt-6-sol"], GPT_6_SOL).long(OVER_272K),
    ModelPrice::new(&["gpt-6-luna"], Rates::paid_write(0.1, 0.01, 0.5)).long(OVER_272K).light(GPT_6_SOL),
    ModelPrice::new(&["gpt-5.6-sol", "gpt-5.6"], GPT_5_6_SOL).long(OVER_272K),
    ModelPrice::new(&["gpt-5.6-terra"], Rates::paid_write(2.0, 0.2, 12.0)).long(OVER_272K),
    ModelPrice::new(&["gpt-5.6-luna"], Rates::paid_write(0.2, 0.02, 1.2)).long(OVER_272K).light(GPT_5_6_SOL),
    ModelPrice::new(&["gpt-5.5"], Rates::flat_write(5.0, 0.5, 30.0)).long(OVER_272K),
    ModelPrice::new(&["gpt-5.5-pro", "gpt-5.4-pro"], Rates::flat_write(30.0, 30.0, 180.0)).long(OVER_272K),
    ModelPrice::new(&["gpt-5.4"], GPT_5_4).long(OVER_272K),
    ModelPrice::new(&["gpt-5.4-mini"], Rates::flat_write(0.75, 0.075, 4.5)).light(GPT_5_4),
    ModelPrice::new(&["gpt-5.4-nano"], Rates::flat_write(0.2, 0.02, 1.25)).light(GPT_5_4),
    ModelPrice::new(
        &["gpt-5.3-codex", "gpt-5.3-codex-spark", "gpt-5.3", "gpt-5.2-codex", "gpt-5.2"],
        Rates::flat_write(1.75, 0.175, 14.0),
    ),
    ModelPrice::new(&["gpt-5.2-pro"], Rates::flat_write(21.0, 21.0, 168.0)),
    ModelPrice::new(&["gpt-5.1-codex-max", "gpt-5.1-codex", "gpt-5.1", "gpt-5-codex", "gpt-5"], GPT_5),
    ModelPrice::new(&["gpt-5.1-codex-mini", "gpt-5-mini"], Rates::flat_write(0.25, 0.025, 2.0)).light(GPT_5),
    ModelPrice::new(&["gpt-5-nano"], Rates::flat_write(0.05, 0.005, 0.4)).light(GPT_5),
    ModelPrice::new(&["gpt-4.1"], GPT_4_1),
    ModelPrice::new(&["gpt-4.1-mini"], Rates::flat_write(0.4, 0.1, 1.6)).light(GPT_4_1),
    ModelPrice::new(&["gpt-4.1-nano"], Rates::flat_write(0.1, 0.025, 0.4)).light(GPT_4_1),
    ModelPrice::new(&["gpt-4o"], GPT_4O),
    ModelPrice::new(&["gpt-4o-mini"], Rates::flat_write(0.15, 0.075, 0.6)).light(GPT_4O),
    ModelPrice::new(&["o3"], O3),
    ModelPrice::new(&["o4-mini"], Rates::flat_write(1.1, 0.275, 4.4)).light(O3),
    ModelPrice::new(&["gemini-4-argon", "gemini-4-carbon"], Rates::flat_write(4.0, 0.2, 20.0)),
    ModelPrice::new(&["gemini-4-neon"], Rates::flat_write(3.0, 0.15, 15.0)),
    ModelPrice::new(&["gemini-4-hydrogen"], Rates::flat_write(1.5, 0.075, 7.5)),
    ModelPrice::new(&["gemini-3.1-pro"], GEMINI_3_1_PRO).long(OVER_200K),
    ModelPrice::new(
        &["gemini-3.8-flash", "gemini-3.7-flash", "gemini-3.6-flash"],
        Rates::flat_write(0.75, 0.075, 3.75),
    )
    .light(GEMINI_3_1_PRO),
    ModelPrice::new(&["gemini-3.5-flash"], Rates::flat_write(1.5, 0.15, 9.0)).light(GEMINI_3_1_PRO),
    ModelPrice::new(&["gemini-3.5-flash-lite"], Rates::flat_write(0.3, 0.03, 2.5)).light(GEMINI_3_1_PRO),
    ModelPrice::new(&["gemini-3.1-flash-lite"], Rates::flat_write(0.25, 0.025, 1.5)).light(GEMINI_3_1_PRO),
    ModelPrice::new(&["gemini-3-flash"], Rates::flat_write(0.5, 0.05, 3.0)).light(GEMINI_3_1_PRO),
    ModelPrice::new(&["gemini-2.5-pro"], GEMINI_2_5_PRO).long(OVER_200K),
    ModelPrice::new(&["gemini-2.5-flash"], Rates::flat_write(0.3, 0.03, 2.5)).light(GEMINI_2_5_PRO),
    ModelPrice::new(&["gemini-2.5-flash-lite"], Rates::flat_write(0.1, 0.01, 0.4)).light(GEMINI_2_5_PRO),
    ModelPrice::new(&["deepseek-v4-pro"], Rates::flat_write(1.32, 0.044, 3.96)),
    ModelPrice::new(&["deepseek-v4-flash", "deepseek-flash"], Rates::flat_write(0.3, 0.006, 1.2)),
    ModelPrice::new(&["deepseek-chat", "deepseek-reasoner"], Rates::flat_write(0.28, 0.028, 0.42)),
    ModelPrice::new(&["deepseek-v3.2"], Rates::flat_write(0.28, 0.028, 0.4)),
    ModelPrice::new(&["deepseek-v3"], Rates::flat_write(0.27, 0.07, 1.1)),
    ModelPrice::new(&["deepseek-r1"], Rates::flat_write(0.55, 0.14, 2.19)),
];

// Esforço, canal e data de publicação não mudam o preço do modelo.
const NEUTRAL_SUFFIXES: &[&str] = &[
    "-minimal", "-low", "-medium", "-high", "-xhigh", "-max", "-thinking", "-preview", "-latest", "-customtools",
];

fn strip_release_date(name: &str) -> Option<&str> {
    let is_date = |date: &str| {
        let digits = date.replace('-', "");
        digits.len() == 8 && digits.starts_with("20") && digits.bytes().all(|b| b.is_ascii_digit())
    };
    ["-", "@"].iter().find_map(|separator| {
        [8, 10].into_iter().find_map(|len| {
            let start = name.len().checked_sub(len)?;
            let head = name.get(..start)?.strip_suffix(separator)?;
            is_date(&name[start..]).then_some(head)
        })
    })
}

fn normalized(model: &str) -> String {
    let bare = model.trim().rsplit('/').next().unwrap_or_default().to_ascii_lowercase();
    let bare = bare.split(['[', ':']).next().unwrap_or_default().trim();
    if bare.starts_with("claude-") { bare.replace('.', "-") } else { bare.to_string() }
}

// Versão fora da tabela fica sem preço: usar o de outra versão da família publicaria um custo falso.
pub(super) fn price_of(model: &str) -> Option<&'static ModelPrice> {
    let name = normalized(model);
    let mut candidate = name.as_str();
    loop {
        if let Some(price) = PRICES.iter().find(|price| price.models.contains(&candidate)) {
            return Some(price);
        }
        candidate = NEUTRAL_SUFFIXES
            .iter()
            .find_map(|suffix| candidate.strip_suffix(suffix))
            .or_else(|| strip_release_date(candidate))?;
    }
}
