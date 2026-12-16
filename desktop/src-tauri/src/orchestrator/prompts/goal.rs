use crate::i18n::format;
use crate::i18n::Locale;
use crate::i18n::TextKey;

pub(super) const GOAL_VERIFIER_ROLE_TEXT: TextKey = TextKey("prompts.goalVerifierRole");

pub(super) const NO_NAMES: TextKey = TextKey("prompts.noNames");

pub(super) const ALTERNATE_INSTRUCTION: TextKey = TextKey("prompts.alternateInstruction");

pub(super) const GOAL_NEXT_STEP: &str = "prompts.goalNextStep";

pub(super) const GOAL_CONTINUATION: &str = "prompts.goalContinuation";

pub(super) const REJECTION_ATTEMPTS_LEFT: &str = "prompts.rejectionAttemptsLeft";

pub(super) const REJECTION_PREFIX: TextKey = TextKey("prompts.rejectionPrefix");

pub(in crate::orchestrator) fn rejection_prefix(locale: Locale) -> &'static str {
    REJECTION_PREFIX.get(locale)
}

pub(in crate::orchestrator) fn rejection_attempts_left(left: u32, locale: Locale) -> String {
    format(
        locale,
        REJECTION_ATTEMPTS_LEFT,
        &[("left", &left.to_string())],
    )
}

pub(in crate::orchestrator) fn goal_continuation(
    reason: &str,
    next: &str,
    left: u32,
    locale: Locale,
) -> String {
    let next_step = if next.is_empty() {
        String::new()
    } else {
        format(locale, GOAL_NEXT_STEP, &[("next", next)])
    };
    format(
        locale,
        GOAL_CONTINUATION,
        &[
            ("reason", reason),
            ("next", &next_step),
            ("left", &left.to_string()),
        ],
    )
}

pub(in crate::orchestrator) fn alternate_instruction(locale: Locale) -> &'static str {
    ALTERNATE_INSTRUCTION.get(locale)
}

pub(in crate::orchestrator) fn no_names(locale: Locale) -> &'static str {
    NO_NAMES.get(locale)
}

pub(in crate::orchestrator) fn goal_verifier_role(locale: Locale) -> &'static str {
    GOAL_VERIFIER_ROLE_TEXT.get(locale)
}
