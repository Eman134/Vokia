use crate::claude::ToolActivity;

use super::redact::redact_work_step_text;
use super::text::{collapse_whitespace, tail_chars, truncate_chars};
use super::{MAX_COMMAND_OUTPUT_TAIL_CHARS, MAX_STEP_CHARS};

const MAX_OUTPUT_REDACT_WINDOW_CHARS: usize = 8_192;
const DEFAULT_STATUS: &str = "ok";
const OUTPUT_INDENT: &str = "  ";
const CREATE_TOOL_NAMES: [&str; 5] = ["write", "write_file", "write_to_file", "create", "create_file"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileChangeKind {
    Edit,
    Create,
    Delete,
}

impl FileChangeKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Create => "create",
            Self::Delete => "delete",
        }
    }

    pub(super) fn infer(tool: &ToolActivity) -> Self {
        let lower = tool.name.to_ascii_lowercase();
        if lower.contains("delete") || lower.contains("remove") {
            return Self::Delete;
        }
        if CREATE_TOOL_NAMES.contains(&lower.as_str()) && tool.removed.unwrap_or(0) == 0 {
            return Self::Create;
        }
        Self::Edit
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileChange {
    pub kind: FileChangeKind,
    pub path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WorkStep {
    Command {
        command: String,
        exit_code: Option<i32>,
        status: String,
        output_tail: Option<String>,
    },
    Files {
        status: String,
        changes: Vec<FileChange>,
    },
    Tool {
        server: Option<String>,
        name: String,
        args: Option<String>,
        status: String,
    },
    WebSearch {
        query: String,
    },
    Note {
        text: String,
    },
}

impl WorkStep {
    pub(super) fn render(self) -> Option<String> {
        let rendered = match self {
            WorkStep::Command { command, exit_code, status, output_tail } => {
                render_command(&command, exit_code, &status, output_tail.as_deref())
            }
            WorkStep::Files { status, changes } => render_files(&status, changes),
            WorkStep::Tool { server, name, args, status } => {
                render_tool(server.as_deref(), &name, args.as_deref(), &status)
            }
            WorkStep::WebSearch { query } => clean(&query).map(|query| format!("searched: {query}")),
            WorkStep::Note { text } => clean(&text).map(|text| format!("note: {text}")),
        }?;
        Some(truncate_chars(&rendered, MAX_STEP_CHARS))
    }
}

fn clean(text: &str) -> Option<String> {
    Some(collapse_whitespace(&redact_work_step_text(text))).filter(|clean| !clean.is_empty())
}

fn status_or_default(status: &str) -> String {
    Some(collapse_whitespace(status))
        .filter(|clean| !clean.is_empty())
        .unwrap_or_else(|| DEFAULT_STATUS.to_string())
}

fn render_command(command: &str, exit_code: Option<i32>, status: &str, output: Option<&str>) -> Option<String> {
    let cmd = clean(command)?;
    let status_part = match exit_code {
        Some(code) => format!("exit {code}"),
        None => status_or_default(status),
    };
    let mut line = format!("$ {cmd} ({status_part})");
    let tail = output.map(sanitize_command_output_tail).unwrap_or_default();
    if !tail.is_empty() {
        let indented = tail.lines().map(|l| format!("{OUTPUT_INDENT}{l}")).collect::<Vec<_>>().join("\n");
        line.push('\n');
        line.push_str(&indented);
    }
    Some(line)
}

fn render_files(status: &str, changes: Vec<FileChange>) -> Option<String> {
    let items: Vec<String> = changes
        .into_iter()
        .filter_map(|change| clean(&change.path).map(|path| format!("{} {path}", change.kind.as_str())))
        .collect();
    if items.is_empty() {
        return None;
    }
    Some(format!("files ({}): {}", status_or_default(status), items.join(", ")))
}

fn render_tool(server: Option<&str>, name: &str, args: Option<&str>, status: &str) -> Option<String> {
    let name = clean(name)?;
    let qualified = match server.and_then(clean) {
        Some(server) => format!("{server}/{name}"),
        None => name,
    };
    let status = status_or_default(status);
    // ` :: ` é o separador que o front lê para mostrar o detalhe da ferramenta.
    Some(match args.and_then(clean) {
        Some(args) => format!("tool {qualified} :: {args} ({status})"),
        None => format!("tool {qualified} ({status})"),
    })
}

fn sanitize_command_output_tail(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let window = tail_chars(trimmed, MAX_OUTPUT_REDACT_WINDOW_CHARS);
    let redacted = redact_work_step_text(&window);
    let tail = tail_chars(redacted.trim(), MAX_COMMAND_OUTPUT_TAIL_CHARS);
    redact_work_step_text(tail.trim())
}
