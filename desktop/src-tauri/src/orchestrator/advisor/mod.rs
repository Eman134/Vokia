mod consult;
mod context;
mod parse;
mod review;
mod triage;

pub(crate) use consult::consult_for_agent;
pub(crate) use context::summarize_activity;
pub(crate) use review::{
    build_revision_prompt, max_review_rounds_for, qa_on_passage, reevaluate_after_return,
    review_delegation, review_delivery, DelegationReviewInput, DelegationReviewOutcome,
};
pub(crate) use triage::{apply_answer, is_advisor_decision, on_plan_approved};

#[cfg(test)]
use parse::{parse_advice, parse_delegation_review, Advice, DelegationVerdict, Verdict};
#[cfg(test)]
use triage::picks_for;

#[cfg(test)]
#[path = "../../../tests/advisor_tests.rs"]
mod tests;
