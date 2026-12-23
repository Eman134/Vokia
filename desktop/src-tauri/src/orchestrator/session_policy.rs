pub const FRESH_AFTER_STALLS: u32 = 2;
pub const SESSION_RECOVERY_LIMIT: u32 = 2;
use crate::claude::TurnUsage;

pub const SESSION_ROTATE_MESSAGES: u32 = 30;
// Cada chamada relê o contexto inteiro; acima disso o pacote de passagem sai mais barato que seguir na mesma sessão,
// mesmo quando a janela do modelo ainda comporta mais.
pub const SESSION_ROTATE_CONTEXT_TOKENS: u64 = 150_000;
pub const SESSION_ROTATE_CONTEXT_TOKENS_ECONOMIC: u64 = 75_000;
const PERCENT_SCALE: u64 = 100;
// Estimativa só para mostrar o tamanho do pacote de passagem; a contagem real é a do provedor.
pub const CHARS_PER_TOKEN: usize = 4;

// Quanto da janela de contexto a última chamada ocupou; sem janela informada pelo provedor, não há percentual.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ContextLoad {
    pub tokens: u64,
    pub window: Option<u64>,
}

impl ContextLoad {
    pub fn from_usage(usage: &TurnUsage) -> Self {
        Self {
            tokens: usage.context_tokens.unwrap_or(0),
            window: usage.context_window,
        }
    }

    pub fn percent(&self) -> Option<u64> {
        let window = self.window.filter(|window| *window > 0)?;
        Some(self.tokens * PERCENT_SCALE / window)
    }
}

// Uma só decisão para os dois pontos que rotacionam: abrir sessão nova e montar o pacote de passagem.
#[cfg_attr(not(test), allow(dead_code))]
pub fn rotation_due(messages: u32, load: &ContextLoad, compact_percent: Option<u8>) -> bool {
    rotation_due_for_economy(messages, load, compact_percent, false)
}

pub fn rotation_due_for_economy(
    messages: u32,
    load: &ContextLoad,
    compact_percent: Option<u8>,
    economic: bool,
) -> bool {
    let token_limit = if economic {
        SESSION_ROTATE_CONTEXT_TOKENS_ECONOMIC
    } else {
        SESSION_ROTATE_CONTEXT_TOKENS
    };
    messages >= SESSION_ROTATE_MESSAGES
        || load.tokens >= token_limit
        || compact_percent.is_some_and(|limit| {
            load.percent()
                .is_some_and(|used| used >= u64::from(limit))
        })
}
pub const SESSION_IDLE_LIMIT_SECS: u64 = 600;
pub const SESSION_REAP_INTERVAL_SECS: u64 = 180;
pub const SESSION_CLOSE_TIMEOUT_SECS: u64 = 3;
pub const MAX_LIVE_SESSIONS: usize = 32;
// Um projeto com muitos cards em paralelo não esgota o limite global e deixa os outros projetos sem sessão.
pub const MAX_LIVE_SESSIONS_PER_PROJECT: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CallMode {
    Fresh,
    Live,
}

pub fn call_mode(fresh_only: bool) -> CallMode {
    if fresh_only {
        CallMode::Fresh
    } else {
        CallMode::Live
    }
}

pub fn degrades_to_fresh(stalls: u32, repeats: u32, recoveries: u32) -> bool {
    stalls >= FRESH_AFTER_STALLS
        || repeats >= FRESH_AFTER_STALLS
        || recoveries >= SESSION_RECOVERY_LIMIT
}
