use crate::i18n::Locale;

use super::super::turn_plan::{TurnPlan, TurnPlanStepStatus};
use super::detection::{detect_next_step_announcement, is_waiting_for_human};
use super::model::{ContinuationConfig, ContinuationDecision, ContinuationStopReason, ContinuationTrigger, TurnEndInput};
use super::prompts::{
    finish_check_prompt, format_continuation_marker, leader_criteria_prompt, next_step_prompt, plan_prompt,
    plan_save_prompt, recovery_prompt,
};
use super::{MAX_FINISH_CHECK_NUDGES, MAX_NEXT_STEP_NUDGES, MAX_PLAN_SAVE_NUDGES, MAX_RECOVERY_NUDGES};

// Motor anti-abandono: ao fim de cada turno decide se insiste sozinho antes de devolver o controle.
// Ordem dos gatilhos: retomada de queda, plano aberto, próximo passo anunciado, verificação pendente.
#[derive(Clone, Debug)]
pub struct PlanContinuation {
    config: ContinuationConfig,
    locale: Locale,
    total_count: u32,
    plan_count: u32,
    next_step_count: u32,
    finish_check_count: u32,
    plan_save_count: u32,
    recovery_count: u32,
    last_plan_signature: Option<String>,
    cancelled: bool,
}

impl Default for PlanContinuation {
    fn default() -> Self {
        Self::new(ContinuationConfig::default(), Locale::default())
    }
}

impl PlanContinuation {
    pub fn new(config: ContinuationConfig, locale: Locale) -> Self {
        Self {
            config,
            locale,
            total_count: 0,
            plan_count: 0,
            next_step_count: 0,
            finish_check_count: 0,
            plan_save_count: 0,
            recovery_count: 0,
            last_plan_signature: None,
            cancelled: false,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn config(&self) -> ContinuationConfig {
        self.config
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn count(&self) -> u32 {
        self.total_count
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn plan_count(&self) -> u32 {
        self.plan_count
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn next_step_count(&self) -> u32 {
        self.next_step_count
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn finish_check_count(&self) -> u32 {
        self.finish_check_count
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn recovery_count(&self) -> u32 {
        self.recovery_count
    }

    pub fn consider(&mut self, input: &TurnEndInput) -> ContinuationDecision {
        if let Some(reason) = self.safety_stop(input) {
            return ContinuationDecision::stopped(reason, None);
        }
        if input.compaction_failed || input.provider_exited_abruptly {
            return self.recover(input);
        }
        if input.plan_unsaved {
            return self.unsaved_plan();
        }
        // Plano aguardando aprovação ou card fora das colunas de execução: nada de implementar ou verificar.
        if input.awaiting_plan_approval || crate::plan_proposal::contains_plan_ready(&input.reply_text) {
            return ContinuationDecision::stopped(ContinuationStopReason::PendingPlanApproval, None);
        }
        if input.blocked_by_card_column {
            return ContinuationDecision::stopped(ContinuationStopReason::BlockedByCardColumn, None);
        }
        self.open_plan(input)
            .or_else(|| self.announced_next_step(input))
            .or_else(|| self.pending_verification(input))
            .unwrap_or(ContinuationDecision::Complete)
    }

    fn safety_stop(&mut self, input: &TurnEndInput) -> Option<ContinuationStopReason> {
        if input.cancelled || self.cancelled {
            self.cancelled = true;
            return Some(ContinuationStopReason::Cancelled);
        }
        if !self.config.enabled {
            return Some(ContinuationStopReason::Disabled);
        }
        if input.usage_limit_paused {
            return Some(ContinuationStopReason::UsageLimitPaused);
        }
        input.has_pending_human_decision.then_some(ContinuationStopReason::PendingHumanDecision)
    }

    // Teto do gatilho primeiro, depois o teto global da cadeia.
    fn capped(&self, trigger: ContinuationTrigger, used: u32, cap: u32, cap_reason: ContinuationStopReason) -> Option<ContinuationDecision> {
        if used >= cap {
            return Some(ContinuationDecision::stopped(cap_reason, Some(trigger)));
        }
        self.over_total(trigger)
    }

    fn over_total(&self, trigger: ContinuationTrigger) -> Option<ContinuationDecision> {
        (self.total_count >= self.config.max_count)
            .then(|| ContinuationDecision::stopped(ContinuationStopReason::MaxCountReached, Some(trigger)))
    }

    fn proceed(&mut self, trigger: ContinuationTrigger, prompt: String) -> ContinuationDecision {
        self.total_count += 1;
        let max_attempts = self.config.max_count;
        ContinuationDecision::Continue {
            trigger,
            attempt: self.total_count,
            max_attempts,
            prompt,
            marker: format_continuation_marker(self.locale, self.total_count, max_attempts, trigger),
        }
    }

    fn recover(&mut self, input: &TurnEndInput) -> ContinuationDecision {
        let trigger =
            if input.compaction_failed { ContinuationTrigger::Compaction } else { ContinuationTrigger::ProviderExit };
        let cap = ContinuationStopReason::RecoveryCapReached;
        if let Some(stop) = self.capped(trigger, self.recovery_count, MAX_RECOVERY_NUDGES, cap) {
            return stop;
        }
        self.recovery_count += 1;
        let open_steps = input.turn_plan.as_ref().map(TurnPlan::open_steps).unwrap_or_default();
        let prompt = recovery_prompt(self.locale, trigger, &input.work_steps_blocks, &open_steps);
        self.proceed(trigger, prompt)
    }

    // #plano-pronto na resposta sem plano gravado no card: cobra o save_item_plan antes de entregar o plano.
    fn unsaved_plan(&mut self) -> ContinuationDecision {
        let trigger = ContinuationTrigger::PlanSave;
        let cap = ContinuationStopReason::PlanSaveCapReached;
        if let Some(stop) = self.capped(trigger, self.plan_save_count, MAX_PLAN_SAVE_NUDGES, cap) {
            return stop;
        }
        self.plan_save_count += 1;
        let prompt = plan_save_prompt(self.locale);
        self.proceed(trigger, prompt)
    }

    // A assinatura das etapas abertas repetida entre turnos indica estagnação.
    fn open_plan(&mut self, input: &TurnEndInput) -> Option<ContinuationDecision> {
        let plan = input.turn_plan.as_ref()?;
        let open_steps = plan.open_steps();
        if open_steps.is_empty() || is_waiting_for_human(&input.reply_text) {
            self.last_plan_signature = None;
            return None;
        }
        let trigger = ContinuationTrigger::Plan;
        let signature = open_steps_signature(plan);
        if self.last_plan_signature.as_deref() == Some(signature.as_str()) {
            return Some(ContinuationDecision::stopped(ContinuationStopReason::Stagnated, Some(trigger)));
        }
        if let Some(stop) = self.over_total(trigger) {
            return Some(stop);
        }
        self.last_plan_signature = Some(signature);
        self.plan_count += 1;
        let prompt = plan_prompt(self.locale, &open_steps);
        Some(self.proceed(trigger, prompt))
    }

    fn announced_next_step(&mut self, input: &TurnEndInput) -> Option<ContinuationDecision> {
        if input.executed_action_tool || !detect_next_step_announcement(&input.reply_text) {
            return None;
        }
        let trigger = ContinuationTrigger::NextStep;
        let cap = ContinuationStopReason::NextStepCapReached;
        if let Some(stop) = self.capped(trigger, self.next_step_count, MAX_NEXT_STEP_NUDGES, cap) {
            return Some(stop);
        }
        self.next_step_count += 1;
        let prompt = next_step_prompt(self.locale, &input.reply_text);
        Some(self.proceed(trigger, prompt))
    }

    // Critérios sem evidência, ou líder encerrando com critérios do plano abertos; pergunta real ao usuário não é cobrada.
    fn pending_verification(&mut self, input: &TurnEndInput) -> Option<ContinuationDecision> {
        let leader_with_open_criteria = input.is_leader && input.has_pending_plan_criteria;
        let unverified_turn = input.executed_action_tool && input.changed_project && !input.has_verification_evidence;
        if input.pending_verification_items.is_empty()
            || !(leader_with_open_criteria || unverified_turn)
            || is_waiting_for_human(&input.reply_text)
        {
            return None;
        }
        let trigger = ContinuationTrigger::FinishCheck;
        let cap = ContinuationStopReason::FinishCheckCapReached;
        if let Some(stop) = self.capped(trigger, self.finish_check_count, MAX_FINISH_CHECK_NUDGES, cap) {
            return Some(stop);
        }
        self.finish_check_count += 1;
        let items = &input.pending_verification_items;
        let prompt = if leader_with_open_criteria {
            leader_criteria_prompt(self.locale, items)
        } else {
            finish_check_prompt(self.locale, items)
        };
        Some(self.proceed(trigger, prompt))
    }
}

pub fn open_steps_signature(plan: &TurnPlan) -> String {
    let open: Vec<(&str, &str, TurnPlanStepStatus)> =
        plan.open_steps().into_iter().map(|step| (step.id.as_str(), step.text.as_str(), step.status)).collect();
    serde_json::to_string(&open).unwrap_or_default()
}
