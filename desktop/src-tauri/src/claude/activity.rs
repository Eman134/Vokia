use std::borrow::Cow;
use std::collections::HashMap;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::console::{ConsoleKind, ConsoleLine};
use crate::commands::dispatcher::{command_domain, APP_PREFIX};
use crate::mcp::tools::is_tool;
use crate::orchestrator::turn_plan::{
    fold_claude_plan_call, fold_claude_plan_result, ClaudePlanState, TurnPlan,
};

const MAX_TOOLS: usize = 100;
const TEXT_MAX_CHARS: usize = 300;
const CHANGE_PREVIEW_MAX_CHARS: usize = 400;
const VOKIA_MOVE_CARD: &str = "mcp__vokia__move_card";
const STARTED_COLUMN: &str = "In progress";
const MIN_CLOCK_THINKING_MS: u64 = 1000;
const MAX_DIFF_LINES: usize = 2000;
const MAX_DIFF_CHARS: usize = 96_000;
const MAX_LCS_CELLS: usize = 200_000;
const MAX_PATCH_HUNKS: usize = 40;
const MAX_PATCH_HUNK_LINES: usize = 400;
const ASSISTANT_KIND: &str = "assistant";
const USER_KIND: &str = "user";
const THINKING_BLOCKS: [&str; 2] = ["thinking", "redacted_thinking"];
const THINKING_SEPARATOR: &str = "\n\n";
const TOOL_USE_BLOCK: &str = "tool_use";
const TOOL_RESULT_BLOCK: &str = "tool_result";
const MCP_PREFIX: &str = "mcp__";
const VOKIA_TOOL_PREFIX: &str = "mcp__vokia__";
const APP_COMMAND_CALL_TOOL: &str = "app_command_call";
const COMMAND_NAME_FIELD: &str = "name";
const COMMAND_ARGUMENTS_FIELD: &str = "arguments";
const SUBJECT_FIELDS: [&str; 8] = [
    "name", "title", "label", "agent", "channel", "itemId", "id", "key",
];
const NESTED_SUBJECT_FIELDS: [&str; 3] = ["draft", "edit", "role"];
const PATCH_ADDED: char = '+';
const PATCH_REMOVED: char = '-';
const FOUND_NAMES_MAX: usize = 20;
const FIRST_LINE: u32 = 1;
const NAME_MAX_CHARS: usize = 120;
const DELEGATION_COMMAND: &str = "maestri ask";
const RESULT_MAX_CHARS: usize = 2000;
const COMMAND_RESULT_TAIL_CHARS: usize = 600;
const ARG_VALUE_MAX_CHARS: usize = 60;
const ARGS_MAX_CHARS: usize = 240;
const ELLIPSIS: char = '…';
// CLIs que chamam MCP por uma ferramenta genérica (o Antigravity usa call_mcp_tool) trazem servidor, ferramenta e argumentos na entrada.
const MCP_PROXY_TOOLS: [&str; 1] = ["call_mcp_tool"];
const MCP_PROXY_SERVER_FIELDS: [&str; 4] = ["ServerName", "server_name", "serverName", "server"];
const MCP_PROXY_TOOL_FIELDS: [&str; 5] = ["ToolName", "tool_name", "toolName", "tool", "name"];
const MCP_PROXY_ARGUMENT_FIELDS: [&str; 4] = ["Arguments", "arguments", "args", "input"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolCategory {
    Read,
    Edit,
    Command,
    Search,
    List,
    Web,
    Mcp,
    App,
    Agent,
    Plan,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ToolStatus {
    Running,
    Ok,
    Failed,
}

// Só o que a captura real confirmou: Read (offset/limit, file.totalLines), Glob (numFiles/filenames),
// TaskCreate (task.id) e TaskUpdate (taskId/status).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ToolDetail {
    Read { from: u32, to: u32 },
    Found { count: u32, names: Vec<String> },
    Created {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    Updated {
        #[serde(rename = "taskId")]
        task_id: String,
        status: String,
    },
    Started {
        #[serde(rename = "cardId")]
        card_id: String,
    },
    #[serde(rename = "command")]
    AppCommand {
        command: String,
        domain: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        subject: Option<String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolChange {
    pub added: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolActivity {
    pub call_id: String,
    pub name: String,
    pub category: ToolCategory,
    pub target: String,
    pub status: ToolStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub added: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub removed: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub change: Option<ToolChange>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<ToolDetail>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<i32>,
    // Resumo compacto dos argumentos de uma ferramenta MCP (`agent=Axiom task=…`), para as etapas mostrarem o que foi chamado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TurnActivity {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_ms: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thinking_text: Option<String>,
    pub tools: Vec<ToolActivity>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub current_step_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<TurnPlan>,
}

struct OpenTool {
    index: usize,
    started_at: Instant,
    patchable: bool,
}

pub(super) struct ActivityParser {
    last_line_at: Instant,
    thinking_ms: Option<u64>,
    thinking_text: Option<String>,
    tools: Vec<ToolActivity>,
    current_step_label: Option<String>,
    plan_state: ClaudePlanState,
    plan: Option<TurnPlan>,
    open: HashMap<String, OpenTool>,
}

impl ActivityParser {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            last_line_at: now,
            thinking_ms: None,
            thinking_text: None,
            tools: Vec::new(),
            current_step_label: None,
            plan_state: ClaudePlanState::default(),
            plan: None,
            open: HashMap::new(),
        }
    }

    // Devolve true quando a linha abriu/fechou uma ferramenta ou atualizou o thinking ao vivo.
    pub(super) fn push_line(&mut self, line: &[u8], now: Instant) -> bool {
        let since_last_line = now.saturating_duration_since(self.last_line_at);
        self.last_line_at = now;
        let Ok(value) = serde_json::from_slice::<Value>(line) else {
            return false;
        };
        match value["type"].as_str() {
            Some(ASSISTANT_KIND) => self.assistant(&value, since_last_line.as_millis() as u64, now),
            Some(USER_KIND) => self.user(&value, now),
            Some("system") if value["subtype"].as_str() == Some("thinking_tokens") => {
                let spent = value["thinking_duration_ms"].as_u64().unwrap_or(0);
                self.thinking_ms = Some(self.thinking_ms.unwrap_or(0).saturating_add(spent));
                true
            }
            _ => false,
        }
    }

    pub(super) fn snapshot(&self) -> TurnActivity {
        TurnActivity {
            thinking_ms: self.thinking_ms,
            thinking_text: self.thinking_text.clone(),
            tools: self.tools.clone(),
            current_step_label: self.current_step_label.clone(),
            plan: self.plan.clone(),
        }
    }

    pub(super) fn finish(self) -> TurnActivity {
        TurnActivity {
            thinking_ms: self.thinking_ms,
            thinking_text: self.thinking_text,
            tools: self.tools,
            current_step_label: None,
            plan: self.plan,
        }
    }

    fn assistant(&mut self, line: &Value, since_last_line_ms: u64, now: Instant) -> bool {
        let Some(blocks) = line["message"]["content"].as_array() else {
            return false;
        };
        let mut thought = false;
        let mut opened = false;
        let mut thinking_texts: Vec<&str> = Vec::new();
        for block in blocks {
            match block["type"].as_str() {
                Some(kind) if THINKING_BLOCKS.contains(&kind) => {
                    thought = true;
                    thinking_texts.extend(block["thinking"].as_str().filter(|text| !text.is_empty()));
                }
                Some(TOOL_USE_BLOCK) => opened |= self.start_tool(block, now),
                _ => {}
            }
        }
        let mut changed = opened;
        if thought {
            let spent = line["thinking_duration_ms"]
                .as_u64()
                .unwrap_or_else(|| since_last_line_ms.max(MIN_CLOCK_THINKING_MS));
            self.thinking_ms = Some(self.thinking_ms.unwrap_or(0).saturating_add(spent));
            if !opened && self.open.is_empty() {
                self.current_step_label = None;
            }
            changed = true;
        }
        if !thinking_texts.is_empty() {
            self.append_thinking(&thinking_texts.join(THINKING_SEPARATOR));
            changed = true;
        }
        changed
    }

    fn append_thinking(&mut self, text: &str) {
        match &mut self.thinking_text {
            Some(existing) => {
                existing.push_str(THINKING_SEPARATOR);
                existing.push_str(text);
            }
            None => self.thinking_text = Some(text.to_string()),
        }
    }

    fn start_tool(&mut self, block: &Value, now: Instant) -> bool {
        let Some(call_id) = block["id"].as_str() else {
            return false;
        };
        if self.tools.iter().any(|tool| tool.call_id == call_id) {
            return false;
        }
        let name = block["name"].as_str().unwrap_or_default();
        let input = &block["input"];
        let plan_changed = if let Some(plan) =
            fold_claude_plan_call(&mut self.plan_state, call_id, name, input)
        {
            self.plan = (!plan.is_empty()).then_some(plan);
            true
        } else {
            false
        };
        if self.tools.len() >= MAX_TOOLS {
            return plan_changed;
        }
        let category = category_of(name, input);
        let (added, removed) = written_lines(name, input);
        let change = change_of(name, input);
        self.current_step_label = crate::orchestrator::step_labels::label_for_tool(name, input);
        self.open.insert(
            call_id.to_string(),
            OpenTool {
                index: self.tools.len(),
                started_at: now,
                patchable: matches!(name.to_ascii_lowercase().as_str(), "edit" | "multiedit"),
            },
        );
        self.tools.push(ToolActivity {
            call_id: cut(call_id),
            name: clean(name),
            category,
            target: clean(&target_of(name, input)),
            status: ToolStatus::Running,
            description: description_of(category, input),
            added,
            removed,
            change,
            duration_ms: None,
            detail: entry_detail(name, input),
            result: None,
            exit_code: None,
            args: name.starts_with(MCP_PREFIX).then(|| tool_args_summary(input)).flatten(),
        });
        true
    }

    fn user(&mut self, line: &Value, now: Instant) -> bool {
        let Some(blocks) = line["message"]["content"].as_array() else {
            return false;
        };
        let results: Vec<&Value> = blocks
            .iter()
            .filter(|block| block["type"].as_str() == Some(TOOL_RESULT_BLOCK))
            .collect();
        // O structuredPatch e o tool_use_result ficam na linha, não no bloco: só valem com um único resultado.
        let outcome = match results.as_slice() {
            [_] => Some(&line["tool_use_result"]),
            _ => None,
        };
        let patch = outcome.and_then(|outcome| patch_counts(&outcome["structuredPatch"]));
        let mut closed = false;
        for result in results {
            let tool_use_id = result["tool_use_id"].as_str();
            let is_error = result["is_error"].as_bool() == Some(true);
            if let Some(id) = tool_use_id {
                if let Some(plan) = fold_claude_plan_result(
                    &mut self.plan_state,
                    id,
                    result.get("content"),
                    outcome,
                    is_error,
                ) {
                    self.plan = (!plan.is_empty()).then_some(plan);
                    closed = true;
                }
            }
            let Some(open) = tool_use_id.and_then(|id| self.open.remove(id)) else {
                continue;
            };
            closed = true;
            let tool = &mut self.tools[open.index];
            tool.duration_ms =
                Some(now.saturating_duration_since(open.started_at).as_millis() as u64);
            if is_error {
                tool.status = ToolStatus::Failed;
                tool.added = None;
                tool.removed = None;
                tool.change = None;
                if tool.category == ToolCategory::Command {
                    tool.result = command_result_tail(&result["content"]);
                    tool.exit_code = outcome.and_then(command_exit_code);
                }
                if !matches!(tool.detail, Some(ToolDetail::AppCommand { .. })) {
                    tool.detail = None;
                }
                continue;
            }
            tool.status = ToolStatus::Ok;
            if tool.target.starts_with(DELEGATION_COMMAND) {
                tool.result = result_text(&result["content"]);
            } else if tool.category == ToolCategory::Command {
                tool.result = command_result_tail(&result["content"]);
                tool.exit_code = outcome.and_then(command_exit_code).or(Some(0));
            }
            if let (true, Some((added, removed))) = (open.patchable, patch) {
                tool.added = Some(added);
                tool.removed = Some(removed);
            }
            tool.detail = capped_read(tool.detail.take(), outcome.and_then(total_lines));
            if let Some(detail) = outcome.and_then(|outcome| result_detail(&tool.name, outcome)) {
                tool.detail = Some(detail);
            }
        }
        closed
    }
}

// O conteúdo do tool_result é uma string ou uma lista de blocos de texto.
fn result_text(content: &Value) -> Option<String> {
    let raw = match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("
"),
        _ => return None,
    };
    let text: String = ConsoleLine::new(ConsoleKind::Text, &raw)
        .text
        .chars()
        .take(RESULT_MAX_CHARS)
        .collect();
    (!text.trim().is_empty()).then_some(text)
}

fn command_result_tail(content: &Value) -> Option<String> {
    let raw = match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n"),
        _ => return None,
    };
    let safe = ConsoleLine::new(ConsoleKind::Text, &raw).text;
    let trimmed = safe.trim();
    if trimmed.is_empty() {
        return None;
    }
    let total = trimmed.chars().count();
    let tail: String = if total > COMMAND_RESULT_TAIL_CHARS {
        trimmed.chars().skip(total - COMMAND_RESULT_TAIL_CHARS).collect()
    } else {
        trimmed.to_string()
    };
    Some(tail)
}

fn command_exit_code(outcome: &Value) -> Option<i32> {
    outcome
        .get("exitCode")
        .or_else(|| outcome.get("exit_code"))
        .or_else(|| outcome.get("returnCode"))
        .or_else(|| outcome.get("return_code"))
        .and_then(Value::as_i64)
        .and_then(|code| i32::try_from(code).ok())
}

fn entry_detail(name: &str, input: &Value) -> Option<ToolDetail> {
    if let Some((command, arguments)) = app_command(name, input) {
        return Some(ToolDetail::AppCommand {
            domain: command_domain(&command).map(str::to_string),
            subject: subject_of(arguments),
            command,
        });
    }
    match name.to_ascii_lowercase().as_str() {
        "read" => read_range(input),
        "taskcreate" => Some(ToolDetail::Created { id: None }),
        "taskupdate" => Some(ToolDetail::Updated {
            task_id: name_of(input["taskId"].as_str()?),
            status: name_of(input["status"].as_str()?),
        }),
        VOKIA_MOVE_CARD => started_detail(input),
        _ => None,
    }
}

// Só o movimento para a coluna de andamento inicia a tarefa; o resultado com erro zera o detail.
fn started_detail(input: &Value) -> Option<ToolDetail> {
    if input["column"].as_str()? != STARTED_COLUMN {
        return None;
    }
    Some(ToolDetail::Started {
        card_id: name_of(input["id"].as_str()?),
    })
}

// Sem limit não há fim do intervalo: a linha não mostra nada. Sem offset, a leitura começa na primeira linha.
fn read_range(input: &Value) -> Option<ToolDetail> {
    let limit = u32::try_from(input["limit"].as_u64().filter(|limit| *limit > 0)?).ok()?;
    let from = match input["offset"].as_u64() {
        Some(offset) => u32::try_from(offset).ok()?,
        None => FIRST_LINE,
    };
    Some(ToolDetail::Read {
        from,
        to: from.saturating_add(limit - 1),
    })
}

// O fim do intervalo não passa do total do arquivo; um offset além do fim não lê linha nenhuma.
fn capped_read(detail: Option<ToolDetail>, total: Option<u32>) -> Option<ToolDetail> {
    match (detail, total) {
        (Some(ToolDetail::Read { from, to }), Some(total)) => {
            (from <= total).then_some(ToolDetail::Read { from, to: to.min(total) })
        }
        (detail, _) => detail,
    }
}

fn total_lines(outcome: &Value) -> Option<u32> {
    u32::try_from(outcome["file"]["totalLines"].as_u64()?).ok()
}

fn result_detail(name: &str, outcome: &Value) -> Option<ToolDetail> {
    match name.to_ascii_lowercase().as_str() {
        "glob" => found(outcome),
        "taskcreate" => Some(ToolDetail::Created {
            id: outcome["task"]["id"].as_str().map(str::to_string),
        }),
        _ => None,
    }
}

fn found(outcome: &Value) -> Option<ToolDetail> {
    let count = u32::try_from(outcome["numFiles"].as_u64()?).ok()?;
    let names = outcome["filenames"]
        .as_array()?
        .iter()
        .take(FOUND_NAMES_MAX)
        .filter_map(Value::as_str)
        .map(name_of)
        .collect();
    Some(ToolDetail::Found { count, names })
}

fn name_of(text: &str) -> String {
    clean(text).chars().take(NAME_MAX_CHARS).collect()
}

// Comando do app chamado pelo agente: via a meta-tool `app_command_call` ou direto pelo nome do comando.
// Tool própria do MCP vem primeiro, porque pode ter o mesmo nome de um comando (ex.: list_agents).
fn app_command<'a>(name: &str, input: &'a Value) -> Option<(String, &'a Value)> {
    let bare = name.strip_prefix(VOKIA_TOOL_PREFIX)?;
    if bare == APP_COMMAND_CALL_TOOL {
        let command = input[COMMAND_NAME_FIELD].as_str()?;
        let canonical = command.strip_prefix(APP_PREFIX).unwrap_or(command);
        return Some((canonical.to_string(), &input[COMMAND_ARGUMENTS_FIELD]));
    }
    let canonical = bare.strip_prefix(APP_PREFIX).unwrap_or(bare);
    (command_domain(canonical).is_some() && !is_tool(bare))
        .then(|| (canonical.to_string(), input))
}

// Desembrulha a chamada por proxy no nome `mcp__<servidor>__<ferramenta>` e nos argumentos reais.
pub(crate) fn unwrap_mcp_proxy(name: &str, input: &Value) -> Option<(String, Value)> {
    if !MCP_PROXY_TOOLS.iter().any(|proxy| name.eq_ignore_ascii_case(proxy)) {
        return None;
    }
    let field = |fields: &[&str]| {
        fields
            .iter()
            .find_map(|field| input[*field].as_str().map(str::trim).filter(|text| !text.is_empty()))
    };
    let server = field(&MCP_PROXY_SERVER_FIELDS)?;
    let tool = field(&MCP_PROXY_TOOL_FIELDS)?;
    let arguments = MCP_PROXY_ARGUMENT_FIELDS
        .iter()
        .map(|field| &input[*field])
        .find(|value| !value.is_null())
        .map(|value| match value {
            Value::String(text) => serde_json::from_str(text).unwrap_or_else(|_| value.clone()),
            other => other.clone(),
        })
        .unwrap_or(Value::Null);
    Some((format!("{MCP_PREFIX}{server}__{tool}"), arguments))
}

// `chave=valor` por argumento, valores longos cortados: cabe numa linha de etapa sem despejar o payload.
// Aceita objeto ou JSON em texto (Codex manda `arguments` serializado).
pub(crate) fn tool_args_summary(input: &Value) -> Option<String> {
    let parsed;
    let input = match input {
        Value::String(text) => {
            parsed = serde_json::from_str::<Value>(text).ok()?;
            &parsed
        }
        other => other,
    };
    let Value::Object(fields) = input else {
        return None;
    };
    let pairs: Vec<String> = fields
        .iter()
        .filter(|(_, value)| !value.is_null())
        .map(|(key, value)| {
            let text = match value {
                Value::String(text) => text.split_whitespace().collect::<Vec<_>>().join(" "),
                other => other.to_string(),
            };
            format!("{key}={}", shortened(&text, ARG_VALUE_MAX_CHARS))
        })
        .collect();
    (!pairs.is_empty()).then(|| shortened(&pairs.join(" "), ARGS_MAX_CHARS))
}

fn shortened(text: &str, max_chars: usize) -> String {
    if text.chars().count() <= max_chars {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(max_chars.saturating_sub(1)).collect();
    cut.push(ELLIPSIS);
    cut
}

fn subject_of(arguments: &Value) -> Option<String> {
    subject_in(arguments).or_else(|| {
        NESTED_SUBJECT_FIELDS
            .iter()
            .find_map(|field| subject_in(&arguments[*field]))
    })
}

fn subject_in(object: &Value) -> Option<String> {
    SUBJECT_FIELDS.iter().find_map(|field| {
        let text = match &object[*field] {
            Value::String(text) => text.trim().to_string(),
            Value::Number(number) => number.to_string(),
            _ => return None,
        };
        Some(name_of(&text)).filter(|subject| !subject.is_empty())
    })
}

fn category_of(name: &str, input: &Value) -> ToolCategory {
    if let Some((command, _)) = app_command(name, input) {
        if command == "web_search" {
            return ToolCategory::Web;
        }
        return ToolCategory::App;
    }
    let lower = name.to_ascii_lowercase();
    if lower.starts_with(MCP_PREFIX) {
        return ToolCategory::Mcp;
    }
    match lower.as_str() {
        "read" => ToolCategory::Read,
        "edit" | "multiedit" | "write" | "notebookedit" => ToolCategory::Edit,
        "bash" => ToolCategory::Command,
        "grep" | "glob" => ToolCategory::Search,
        "ls" => ToolCategory::List,
        "webfetch" | "websearch" => ToolCategory::Web,
        "task" | "agent" => ToolCategory::Agent,
        "todowrite" | "taskcreate" | "taskupdate" => ToolCategory::Plan,
        _ => ToolCategory::Other,
    }
}

fn target_of<'a>(name: &str, input: &'a Value) -> Cow<'a, str> {
    if let Some((command, args)) = app_command(name, input) {
        if command == "web_search" {
            if let Some(query) = args.get("query").and_then(Value::as_str) {
                return Cow::Owned(query.to_string());
            }
        }
        return Cow::Owned(command);
    }
    let field = match name.to_ascii_lowercase().as_str() {
        "read" | "edit" | "multiedit" | "write" => "file_path",
        "notebookedit" => "notebook_path",
        "bash" => "command",
        "grep" | "glob" => "pattern",
        "ls" => "path",
        "webfetch" => "url",
        "websearch" => "query",
        "task" | "agent" => "description",
        "taskcreate" => "subject",
        _ => return Cow::Borrowed(""),
    };
    Cow::Borrowed(input[field].as_str().unwrap_or_default())
}

// No Bash o agente diz em uma frase o que o comando faz; é o que se lê antes do comando cru.
fn description_of(category: ToolCategory, input: &Value) -> Option<String> {
    if category != ToolCategory::Command {
        return None;
    }
    let text = input["description"].as_str()?.trim();
    (!text.is_empty()).then(|| clean(text))
}

fn cut(text: &str) -> String {
    text.chars().take(TEXT_MAX_CHARS).collect()
}

fn clean(text: &str) -> String {
    cut(&ConsoleLine::new(ConsoleKind::Text, text).text)
}

// Contagem na chegada do tool_use; o structuredPatch, quando vem no resultado, a substitui no Edit.
fn written_lines(name: &str, input: &Value) -> (Option<u32>, Option<u32>) {
    match name.to_ascii_lowercase().as_str() {
        "write" => match input["content"].as_str() {
            Some(content) => (Some(split_lines(content).len() as u32), Some(0)),
            None => (None, None),
        },
        "edit" => edit_counts(input).map_or((None, None), |(a, r)| (Some(a), Some(r))),
        "multiedit" => {
            let Some(edits) = input["edits"].as_array() else {
                return (None, None);
            };
            let (added, removed) = edits
                .iter()
                .filter_map(edit_counts)
                .fold((0, 0), |(a, r), (added, removed)| (a + added, r + removed));
            (Some(added), Some(removed))
        }
        _ => (None, None),
    }
}

// Trecho que o usuário vê no hover: o início do que foi gravado, e o trecho trocado quando o Edit traz old_string.
fn change_of(name: &str, input: &Value) -> Option<ToolChange> {
    match name.to_ascii_lowercase().as_str() {
        "write" => input["content"].as_str().map(|content| ToolChange {
            added: preview_of(content),
            removed: None,
        }),
        "edit" => {
            let added = input["new_string"].as_str()?;
            Some(ToolChange {
                added: preview_of(added),
                removed: input["old_string"].as_str().map(preview_of),
            })
        }
        _ => None,
    }
}

fn preview_of(text: &str) -> String {
    text.chars().take(CHANGE_PREVIEW_MAX_CHARS).collect()
}

fn edit_counts(input: &Value) -> Option<(u32, u32)> {
    let old = input["old_string"].as_str()?;
    let new = input["new_string"].as_str()?;
    Some(diff_counts(old, new))
}

fn patch_counts(patch: &Value) -> Option<(u32, u32)> {
    let hunks = patch.as_array()?;
    let mut added = 0;
    let mut removed = 0;
    for hunk in hunks.iter().take(MAX_PATCH_HUNKS) {
        let Some(lines) = hunk["lines"].as_array() else {
            continue;
        };
        for line in lines.iter().take(MAX_PATCH_HUNK_LINES) {
            match line.as_str().and_then(|text| text.chars().next()) {
                Some(PATCH_ADDED) => added += 1,
                Some(PATCH_REMOVED) => removed += 1,
                _ => {}
            }
        }
    }
    Some((added, removed))
}

fn split_lines(text: &str) -> Vec<&str> {
    let end = text
        .char_indices()
        .nth(MAX_DIFF_CHARS)
        .map_or(text.len(), |(index, _)| index);
    let mut lines: Vec<&str> = text[..end]
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect();
    if lines.last() == Some(&"") {
        lines.pop();
    }
    lines.truncate(MAX_DIFF_LINES);
    lines
}

// Mesma conta do Orca: linhas fora da subsequência comum mais longa; acima do teto de células, só prefixo e sufixo.
fn diff_counts(old: &str, new: &str) -> (u32, u32) {
    let old_lines = split_lines(old);
    let new_lines = split_lines(new);
    let prefix = old_lines
        .iter()
        .zip(&new_lines)
        .take_while(|(a, b)| a == b)
        .count();
    let suffix = old_lines[prefix..]
        .iter()
        .rev()
        .zip(new_lines[prefix..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let old_mid = &old_lines[prefix..old_lines.len() - suffix];
    let new_mid = &new_lines[prefix..new_lines.len() - suffix];
    if old_mid.len() * new_mid.len() > MAX_LCS_CELLS {
        return (new_mid.len() as u32, old_mid.len() as u32);
    }
    let common = lcs_length(old_mid, new_mid);
    (
        (new_mid.len() - common) as u32,
        (old_mid.len() - common) as u32,
    )
}

fn lcs_length(old: &[&str], new: &[&str]) -> usize {
    let mut previous = vec![0usize; new.len() + 1];
    let mut current = vec![0usize; new.len() + 1];
    for old_line in old {
        for (column, new_line) in new.iter().enumerate() {
            current[column + 1] = if old_line == new_line {
                previous[column] + 1
            } else {
                current[column].max(previous[column + 1])
            };
        }
        std::mem::swap(&mut previous, &mut current);
    }
    previous[new.len()]
}

#[cfg(test)]
#[path = "../../tests/activity_tests.rs"]
mod tests;
