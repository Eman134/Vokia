use std::path::Path;
use std::time::Duration;

use serde_json::{json, Value as Json};

use crate::claude::{Access, ClaudeError};
use crate::i18n::{self, Locale};
use crate::providers::{CommandInvocation, ProviderCommand};

use super::errors::classify_app_server_error;
use super::process::ServerKey;
use super::rpc::CodexRpcClient;
use super::sessions::CodexIdleSessions;
use super::thread_params::ThreadParams;

const METHOD_SKILLS_LIST: &str = "skills/list";
const METHOD_REVIEW_START: &str = "review/start";
const METHOD_COMPACT_START: &str = "thread/compact/start";

const REVIEW: &str = "review";
const COMPACT: &str = "compact";
const INIT: &str = "init";
// O app-server não publica os comandos do terminal do Codex; estes são os que têm chamada equivalente nele.
const BUILTIN_COMMANDS: [(&str, &str, Option<&str>); 3] = [
    (REVIEW, "adapters.codexCommands.review", Some("adapters.codexCommands.reviewHint")),
    (COMPACT, "adapters.codexCommands.compact", None),
    (INIT, "adapters.codexCommands.init", None),
];

struct CodexSkill {
    name: String,
    description: String,
    path: String,
}

impl CodexSkill {
    fn parse(skill: &Json) -> Option<Self> {
        let text = |pointer: &str| skill.pointer(pointer).and_then(Json::as_str).filter(|text| !text.trim().is_empty());
        if skill.get("enabled").and_then(Json::as_bool) == Some(false) {
            return None;
        }
        Some(Self {
            name: text("/name")?.to_string(),
            description: text("/interface/shortDescription")
                .or_else(|| text("/shortDescription"))
                .or_else(|| text("/description"))
                .unwrap_or_default()
                .to_string(),
            path: text("/path")?.to_string(),
        })
    }
}

impl CodexRpcClient {
    async fn skills(&self, dir: &Path, rpc_timeout: Duration) -> Result<Vec<CodexSkill>, ClaudeError> {
        let result = self
            .request(METHOD_SKILLS_LIST, json!({ "cwds": [dir.to_string_lossy()] }), rpc_timeout)
            .await
            .map_err(|err| classify_app_server_error(&err.to_string(), "", None))?;
        let entries = result.get("data").and_then(Json::as_array).into_iter().flatten();
        Ok(entries
            .filter_map(|entry| entry.get("skills").and_then(Json::as_array))
            .flatten()
            .filter_map(CodexSkill::parse)
            .collect())
    }

    pub(super) async fn start_command(
        &self,
        thread_id: &str,
        command: &CommandInvocation,
        params: &ThreadParams<'_>,
        rpc_timeout: Duration,
    ) -> Result<(), ClaudeError> {
        let locale = params.mcp.map(|session| session.locale()).unwrap_or_default();
        match command.name.as_str() {
            REVIEW => {
                let target = if command.args.is_empty() {
                    json!({ "type": "uncommittedChanges" })
                } else {
                    json!({ "type": "custom", "instructions": command.args })
                };
                let body = json!({ "threadId": thread_id, "target": target });
                self.start_rpc_command(METHOD_REVIEW_START, body, params, rpc_timeout).await
            }
            COMPACT => {
                let body = json!({ "threadId": thread_id });
                self.start_rpc_command(METHOD_COMPACT_START, body, params, rpc_timeout).await
            }
            INIT => {
                let prompt = format!("{}\n\n{}", i18n::text(locale, "adapters.codexInitPrompt"), command.args);
                let input = json!([{ "type": "text", "text": prompt.trim_end() }]);
                self.start_input(thread_id, input, params, rpc_timeout).await
            }
            name => {
                let skills = self.skills(params.access.working_dir(), rpc_timeout).await?;
                let skill = skills.into_iter().find(|skill| skill.name == name).ok_or_else(|| {
                    ClaudeError::Reported(i18n::format(locale, "adapters.codexUnknownCommand", &[("name", name)]))
                })?;
                let mention = format!("${name} {}", command.args);
                let input = json!([
                    { "type": "text", "text": mention.trim_end() },
                    { "type": "skill", "name": skill.name, "path": skill.path },
                ]);
                self.start_input(thread_id, input, params, rpc_timeout).await
            }
        }
    }

    async fn start_input(
        &self,
        thread_id: &str,
        input: Json,
        params: &ThreadParams<'_>,
        rpc_timeout: Duration,
    ) -> Result<(), ClaudeError> {
        self.turn_start_with_input(thread_id, input, params.model, params.access, params.provider, rpc_timeout)
            .await
            .map(|_| ())
    }

    async fn start_rpc_command(
        &self,
        method: &str,
        body: Json,
        params: &ThreadParams<'_>,
        rpc_timeout: Duration,
    ) -> Result<(), ClaudeError> {
        self.request(method, body, rpc_timeout)
            .await
            .map(|_| ())
            .map_err(|err| classify_app_server_error(&err.to_string(), params.model, params.provider))
    }
}

impl CodexIdleSessions {
    pub async fn list_commands(
        &self,
        program: &Path,
        user_args: &[String],
        access: Access<'_>,
        locale: Locale,
    ) -> Result<Vec<ProviderCommand>, ClaudeError> {
        let server_key = ServerKey::new(program, user_args);
        let client = self.ensure_server(&server_key, None).await?;
        let skills = client.skills(access.working_dir(), self.config.rpc_timeout).await?;
        self.touch_server(&server_key, std::time::Instant::now()).await;
        let builtins = BUILTIN_COMMANDS.iter().map(|(name, description, hint)| ProviderCommand {
            name: (*name).to_string(),
            description: i18n::text(locale, description).to_string(),
            argument_hint: hint.map(|key| i18n::text(locale, key).to_string()),
        });
        let skills = skills
            .into_iter()
            .filter(|skill| BUILTIN_COMMANDS.iter().all(|(name, ..)| *name != skill.name))
            .map(|skill| ProviderCommand { name: skill.name, description: skill.description, argument_hint: None });
        Ok(builtins.chain(skills).collect())
    }
}
