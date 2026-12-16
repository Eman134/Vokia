use super::normalize::normalize_turn_plan;
use serde::Deserialize;
use serde::Serialize;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering;

pub const MAX_TURN_PLAN_STEPS: usize = 100;

pub const MAX_PLAN_EXPLANATION_CHARS: usize = 500;

pub const MAX_PLAN_STEP_TEXT_CHARS: usize = 300;

pub const MAX_PLAN_STEP_ID_CHARS: usize = 120;

pub(super) static TURN_COUNTER: AtomicU64 = AtomicU64::new(0);

pub(crate) fn next_turn_id() -> String {
    let seq = TURN_COUNTER.fetch_add(1, Ordering::Relaxed) + 1;
    format!("turn-{seq}")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnPlanStepStatus {
    Pending,
    InProgress,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnPlanStep {
    pub id: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_text: Option<String>,
    pub status: TurnPlanStepStatus,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnPlan {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub explanation: Option<String>,
    pub steps: Vec<TurnPlanStep>,
}

impl TurnPlan {
    pub fn normalize(self) -> Self {
        normalize_turn_plan(self)
    }

    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn completed_count(&self) -> usize {
        self.steps
            .iter()
            .filter(|step| step.status == TurnPlanStepStatus::Completed)
            .count()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn open_steps(&self) -> Vec<&TurnPlanStep> {
        self.steps
            .iter()
            .filter(|step| step.status != TurnPlanStepStatus::Completed)
            .collect()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_all_completed(&self) -> bool {
        !self.steps.is_empty()
            && self
                .steps
                .iter()
                .all(|step| step.status == TurnPlanStepStatus::Completed)
    }
}
