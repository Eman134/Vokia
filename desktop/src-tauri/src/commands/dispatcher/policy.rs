use serde_json::Value;

use crate::i18n::{command_field, Locale};

use super::schemas::empty_object_schema;
use super::scope::Scope;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandPolicy {
    Read,
    ProjectWrite,
    ConfirmByUser,
    UiOnly,
}

impl CommandPolicy {
    pub const fn is_agent_callable(self) -> bool {
        matches!(
            self,
            CommandPolicy::Read | CommandPolicy::ProjectWrite | CommandPolicy::ConfirmByUser
        )
    }
}

pub struct CommandMeta {
    pub domain: &'static str,
    pub name: &'static str,
    pub policy: CommandPolicy,
    pub scope: Scope,
    pub schema: Schema,
}

impl CommandMeta {
    pub fn description(&self, locale: Locale) -> &'static str {
        command_field(locale, self.name, "description")
    }

    pub fn when_to_use(&self, locale: Locale) -> &'static str {
        command_field(locale, self.name, "whenToUse")
    }
}

type Schema = fn(Locale) -> Value;

pub(super) const fn read(domain: &'static str, name: &'static str, scope: Scope, schema: Schema) -> CommandMeta {
    CommandMeta { domain, name, policy: CommandPolicy::Read, scope, schema }
}

pub(super) const fn write(domain: &'static str, name: &'static str, scope: Scope, schema: Schema) -> CommandMeta {
    CommandMeta { domain, name, policy: CommandPolicy::ProjectWrite, scope, schema }
}

pub(super) const fn confirm_by_user(
    domain: &'static str,
    name: &'static str,
    scope: Scope,
    schema: Schema,
) -> CommandMeta {
    CommandMeta { domain, name, policy: CommandPolicy::ConfirmByUser, scope, schema }
}

pub(super) const fn ui_only(domain: &'static str, name: &'static str) -> CommandMeta {
    CommandMeta { domain, name, policy: CommandPolicy::UiOnly, scope: Scope::Global, schema: empty_object_schema }
}
