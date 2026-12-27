use serde::Serialize;
use serde_json::Value as Json;

use super::model::ProviderProtocol;

const COMMAND_PREFIX: char = '/';
// Comandos que a CLI do Claude reserva para os próprios ambientes remotos.
const INTERNAL_COMMAND_PREFIX: &str = "__";

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderCommand {
    pub name: String,
    pub description: String,
    pub argument_hint: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandInvocation {
    pub name: String,
    pub args: String,
}

impl CommandInvocation {
    // `/usr/bin` não é comando: o nome vai até o primeiro espaço e não tem outra barra.
    pub fn parse(text: &str) -> Option<Self> {
        let body = text.trim().strip_prefix(COMMAND_PREFIX)?;
        let (name, args) = body.split_once(char::is_whitespace).unwrap_or((body, ""));
        let is_name = name.starts_with(char::is_alphanumeric)
            && name.chars().all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ':' | '.'));
        is_name.then(|| Self { name: name.to_string(), args: args.trim().to_string() })
    }

    pub fn text(&self) -> String {
        format!("{COMMAND_PREFIX}{} {}", self.name, self.args).trim_end().to_string()
    }
}

impl ProviderProtocol {
    pub fn runs_commands(self) -> bool {
        matches!(self, Self::ClaudeLive | Self::CodexAppServer | Self::Acp)
    }
}

pub fn parse_claude_initialize_commands(json_line: &str) -> Option<Vec<ProviderCommand>> {
    let value: Json = serde_json::from_str(json_line.trim()).ok()?;
    value.pointer("/response/response/commands").map(parse_command_list)
}

// Serve ao `initialize` do Claude (`argumentHint`) e ao ACP (`input.hint`).
pub fn parse_command_list(items: &Json) -> Vec<ProviderCommand> {
    let text = |value: Option<&Json>| value.and_then(Json::as_str).map(str::trim).unwrap_or_default().to_string();
    let mut commands: Vec<ProviderCommand> = Vec::new();
    for item in items.as_array().into_iter().flatten() {
        let name = text(item.get("name")).trim_start_matches(COMMAND_PREFIX).to_string();
        let known = commands.iter().any(|command| command.name == name);
        if name.is_empty() || known || name.starts_with(INTERNAL_COMMAND_PREFIX) {
            continue;
        }
        let hint = text(item.get("argumentHint").or_else(|| item.pointer("/input/hint")));
        commands.push(ProviderCommand {
            name,
            description: text(item.get("description")),
            argument_hint: (!hint.is_empty()).then_some(hint),
        });
    }
    commands
}

#[cfg(test)]
#[path = "../../tests/provider_slash_commands_tests.rs"]
mod tests;
