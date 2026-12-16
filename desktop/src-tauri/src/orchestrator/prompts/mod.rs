mod goal;
mod interpreter;
mod maestro;
mod role;
mod step;
mod tool_hints;

pub(super) use goal::{
    alternate_instruction, goal_continuation, goal_verifier_role, no_names,
    rejection_attempts_left, rejection_prefix,
};
pub(super) use interpreter::interpreter_role;
pub(super) use maestro::maestro_role;
#[cfg(test)]
pub(super) use role::role;
pub(super) use role::{channel_note, general_channel_note, role_with_options};
pub(crate) use step::variables_listing;
pub(super) use step::StepPrompts;
#[cfg(test)]
pub(super) use tool_hints::web_search_prompt_hint;
pub(super) use tool_hints::{firecrawl_prompt_hint, shell_prompt_hint, ToolPromptMode};

#[cfg(test)]
mod tests;
