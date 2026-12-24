use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{DbState, SETTING_CONTINUATION_ENABLED, SETTING_CONTINUATION_MAX_COUNT};
use crate::i18n::{self, Locale};

use super::super::turn_plan::TurnPlan;
use super::{DEFAULT_CONTINUATION_ENABLED, DEFAULT_CONTINUATION_MAX_COUNT, MAX_CONTINUATION_MAX_COUNT};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContinuationConfig {
    pub enabled: bool,
    pub max_count: u32,
}

impl Default for ContinuationConfig {
    fn default() -> Self {
        Self { enabled: DEFAULT_CONTINUATION_ENABLED, max_count: DEFAULT_CONTINUATION_MAX_COUNT }
    }
}

// Configuração ausente ou ilegível cai nos padrões; o teto do usuário nunca passa de MAX_CONTINUATION_MAX_COUNT.
pub fn load_continuation_config(app: &AppHandle) -> ContinuationConfig {
    let db_state = app.state::<DbState>();
    let Some(settings) = db_state.db().and_then(|db| db.load_settings().ok()) else {
        return ContinuationConfig::default();
    };
    let enabled = settings.get(SETTING_CONTINUATION_ENABLED).map_or(DEFAULT_CONTINUATION_ENABLED, |v| v == "true");
    let max_count = settings
        .get(SETTING_CONTINUATION_MAX_COUNT)
        .and_then(|v| v.parse::<u32>().ok())
        .map_or(DEFAULT_CONTINUATION_MAX_COUNT, |v| v.min(MAX_CONTINUATION_MAX_COUNT));
    ContinuationConfig { enabled, max_count }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContinuationTrigger {
    Plan,
    NextStep,
    FinishCheck,
    PlanSave,
    Compaction,
    ProviderExit,
}

impl ContinuationTrigger {
    pub fn label(self, locale: Locale) -> &'static str {
        let key = match self {
            Self::Plan => "orchestrator.continuation.triggers.plan",
            Self::NextStep => "orchestrator.continuation.triggers.nextStep",
            Self::FinishCheck => "orchestrator.continuation.triggers.finishCheck",
            Self::PlanSave => "orchestrator.continuation.triggers.planSave",
            Self::Compaction => "orchestrator.continuation.triggers.compaction",
            Self::ProviderExit => "orchestrator.continuation.triggers.providerExit",
        };
        i18n::text(locale, key)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContinuationStopReason {
    Disabled,
    Cancelled,
    UsageLimitPaused,
    PendingHumanDecision,
    PendingPlanApproval,
    BlockedByCardColumn,
    Stagnated,
    MaxCountReached,
    NextStepCapReached,
    FinishCheckCapReached,
    PlanSaveCapReached,
    RecoveryCapReached,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContinuationDecision {
    Continue {
        trigger: ContinuationTrigger,
        attempt: u32,
        max_attempts: u32,
        prompt: String,
        marker: String,
    },
    Stopped {
        reason: ContinuationStopReason,
        trigger: Option<ContinuationTrigger>,
    },
    Complete,
}

impl ContinuationDecision {
    pub(super) fn stopped(reason: ContinuationStopReason, trigger: Option<ContinuationTrigger>) -> Self {
        Self::Stopped { reason, trigger }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TurnFailureKind {
    Compaction,
    ProviderExit,
    Other,
}

#[derive(Clone, Debug, Default)]
pub struct TurnEndInput {
    pub reply_text: String,
    pub turn_plan: Option<TurnPlan>,
    pub executed_action_tool: bool,
    pub has_pending_human_decision: bool,
    pub usage_limit_paused: bool,
    pub cancelled: bool,
    pub pending_verification_items: Vec<String>,
    pub has_verification_evidence: bool,
    pub changed_project: bool,
    pub is_leader: bool,
    pub has_pending_plan_criteria: bool,
    pub awaiting_plan_approval: bool,
    pub plan_unsaved: bool,
    pub blocked_by_card_column: bool,
    pub compaction_failed: bool,
    pub provider_exited_abruptly: bool,
    pub work_steps_blocks: Vec<String>,
}
