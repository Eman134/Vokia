use super::super::session_policy::CHARS_PER_TOKEN;
use super::{
    HANDOFF_CONTINUITY_BUDGET, HANDOFF_MAX_CHARS, HANDOFF_OLDER_BUDGET, HANDOFF_RECENT_BUDGET,
    HANDOFF_WORK_STEPS_BUDGET,
};

// O pacote de passagem ocupa até esta fatia da janela de contexto do modelo.
const WINDOW_SHARE_PERCENT: u64 = 10;
const MIN_PACKET_CHARS: usize = 16_000;
const MAX_PACKET_CHARS: usize = 48_000;
const ECONOMIC_MIN_PACKET_CHARS: usize = 8_000;
const ECONOMIC_MAX_PACKET_CHARS: usize = 16_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HandoffBudgets {
    pub max: usize,
    pub recent: usize,
    pub older: usize,
    pub work_steps: usize,
    pub continuity: usize,
}

impl Default for HandoffBudgets {
    fn default() -> Self {
        Self {
            max: HANDOFF_MAX_CHARS,
            recent: HANDOFF_RECENT_BUDGET,
            older: HANDOFF_OLDER_BUDGET,
            work_steps: HANDOFF_WORK_STEPS_BUDGET,
            continuity: HANDOFF_CONTINUITY_BUDGET,
        }
    }
}

impl HandoffBudgets {
    // Janela desconhecida usa o pacote padrão; janela conhecida escala as mesmas proporções, dentro de um piso e um teto.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn for_window(window_tokens: Option<u64>) -> Self {
        Self::for_window_with_economy(window_tokens, false)
    }

    // No modo econômico, o pacote de passagem fica mais curto para poupar tokens na abertura da nova sessão.
    pub fn for_window_with_economy(window_tokens: Option<u64>, economic: bool) -> Self {
        if economic {
            let max = match window_tokens.filter(|window| *window > 0) {
                Some(window) => {
                    let share = window.saturating_mul(WINDOW_SHARE_PERCENT / 2) / 100;
                    usize::try_from(share)
                        .unwrap_or(usize::MAX)
                        .saturating_mul(CHARS_PER_TOKEN)
                        .clamp(ECONOMIC_MIN_PACKET_CHARS, ECONOMIC_MAX_PACKET_CHARS)
                }
                None => ECONOMIC_MAX_PACKET_CHARS,
            };
            return Self::scaled_to(max);
        }
        let Some(window) = window_tokens.filter(|window| *window > 0) else {
            return Self::default();
        };
        let share = window.saturating_mul(WINDOW_SHARE_PERCENT) / 100;
        let max = usize::try_from(share).unwrap_or(usize::MAX).saturating_mul(CHARS_PER_TOKEN);
        Self::scaled_to(max.clamp(MIN_PACKET_CHARS, MAX_PACKET_CHARS))
    }

    fn scaled_to(max: usize) -> Self {
        let scale = |part: usize| part * max / HANDOFF_MAX_CHARS;
        let older = scale(HANDOFF_OLDER_BUDGET);
        let work_steps = scale(HANDOFF_WORK_STEPS_BUDGET);
        let continuity = scale(HANDOFF_CONTINUITY_BUDGET);
        Self { max, recent: max - older - work_steps - continuity, older, work_steps, continuity }
    }
}
