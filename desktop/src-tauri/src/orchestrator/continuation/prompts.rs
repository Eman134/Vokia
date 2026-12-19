use crate::i18n::{self, Locale};

use super::super::turn_plan::{TurnPlanStep, TurnPlanStepStatus};
use super::super::work_steps::{preserve_head_and_tail, HANDOFF_WORK_STEPS_BUDGET};
use super::model::ContinuationTrigger;

const NEXT_STEP_EXCERPT_CHARS: usize = 240;
const MAX_PENDING_ITEMS: usize = 12;

fn text(locale: Locale, key: &str) -> String {
    i18n::text(locale, &format!("orchestrator.continuation.{key}")).to_string()
}

pub fn format_continuation_marker(
    locale: Locale,
    attempt: u32,
    max_attempts: u32,
    trigger: ContinuationTrigger,
) -> String {
    i18n::format(
        locale,
        "orchestrator.continuation.marker",
        &[("attempt", &attempt.to_string()), ("max", &max_attempts.to_string()), ("label", trigger.label(locale))],
    )
}

fn step_lines(locale: Locale, steps: &[&TurnPlanStep]) -> Vec<String> {
    steps
        .iter()
        .map(|step| {
            let status = match step.status {
                TurnPlanStepStatus::InProgress => "stepStatus.inProgress",
                TurnPlanStepStatus::Pending => "stepStatus.pending",
                TurnPlanStepStatus::Completed => "stepStatus.completed",
            };
            format!("- [{}] {}", text(locale, status), step.text)
        })
        .collect()
}

fn item_lines(items: &[String]) -> impl Iterator<Item = String> + '_ {
    items.iter().take(MAX_PENDING_ITEMS).map(|item| item.trim()).filter(|item| !item.is_empty()).map(|item| format!("- {item}"))
}

fn framed(locale: Locale, intro: &str, body: impl IntoIterator<Item = String>, outro: &str) -> String {
    let mut lines = vec![text(locale, intro)];
    lines.extend(body);
    lines.push(text(locale, outro));
    lines.join("\n")
}

pub(super) fn plan_prompt(locale: Locale, open_steps: &[&TurnPlanStep]) -> String {
    framed(locale, "planIntro", step_lines(locale, open_steps), "planOutro")
}

pub(super) fn next_step_prompt(locale: Locale, previous_reply: &str) -> String {
    let excerpt = preserve_head_and_tail(locale, previous_reply.trim(), NEXT_STEP_EXCERPT_CHARS);
    i18n::format(locale, "orchestrator.continuation.nextStep", &[("excerpt", &excerpt)])
}

pub(super) fn finish_check_prompt(locale: Locale, pending_items: &[String]) -> String {
    framed(locale, "finishIntro", item_lines(pending_items), "finishOutro")
}

pub(super) fn leader_criteria_prompt(locale: Locale, pending_items: &[String]) -> String {
    framed(locale, "leaderIntro", item_lines(pending_items), "leaderOutro")
}

pub(super) fn plan_save_prompt(locale: Locale) -> String {
    text(locale, "planSave")
}

pub(super) fn recovery_prompt(
    locale: Locale,
    trigger: ContinuationTrigger,
    work_steps_blocks: &[String],
    open_steps: &[&TurnPlanStep],
) -> String {
    let header = match trigger {
        ContinuationTrigger::Compaction => "recoveryCompaction",
        _ => "recoveryProviderExit",
    };
    let mut sections = vec![text(locale, header)];
    if !open_steps.is_empty() {
        let mut plan_lines = vec![text(locale, "recoveryOpenSteps")];
        plan_lines.extend(step_lines(locale, open_steps));
        sections.push(plan_lines.join("\n"));
    }
    let blocks: Vec<&str> = work_steps_blocks.iter().map(|b| b.trim()).filter(|b| !b.is_empty()).collect();
    if !blocks.is_empty() {
        let bounded = preserve_head_and_tail(locale, &blocks.join("\n"), HANDOFF_WORK_STEPS_BUDGET);
        sections.push(format!("{}\n{bounded}", text(locale, "recoveryExecuted")));
    }
    sections.join("\n\n")
}
