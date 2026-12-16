use super::super::console::ConsoleKind;
use super::super::console::ConsoleLine;
use super::model::ToolDetail;
use super::subject::{app_command, name_of, subject_of};
use crate::commands::dispatcher::command_domain;
use serde_json::Value;

pub(super) const COMMAND_RESULT_TAIL_CHARS: usize = 600;

pub(super) const RESULT_MAX_CHARS: usize = 2000;

pub(super) const FIRST_LINE: u32 = 1;

pub(super) const FOUND_NAMES_MAX: usize = 20;

pub(super) const STARTED_COLUMN: &str = "In progress";

pub(super) const VOKIA_MOVE_CARD: &str = "mcp__vokia__move_card";

// O conteúdo do tool_result é uma string ou uma lista de blocos de texto.
pub(super) fn result_text(content: &Value) -> Option<String> {
    let raw = match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| block["text"].as_str())
            .collect::<Vec<_>>()
            .join(
                "
",
            ),
        _ => return None,
    };
    let text: String = ConsoleLine::new(ConsoleKind::Text, &raw)
        .text
        .chars()
        .take(RESULT_MAX_CHARS)
        .collect();
    (!text.trim().is_empty()).then_some(text)
}

pub(super) fn command_result_tail(content: &Value) -> Option<String> {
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
        trimmed
            .chars()
            .skip(total - COMMAND_RESULT_TAIL_CHARS)
            .collect()
    } else {
        trimmed.to_string()
    };
    Some(tail)
}

pub(super) fn command_exit_code(outcome: &Value) -> Option<i32> {
    outcome
        .get("exitCode")
        .or_else(|| outcome.get("exit_code"))
        .or_else(|| outcome.get("returnCode"))
        .or_else(|| outcome.get("return_code"))
        .and_then(Value::as_i64)
        .and_then(|code| i32::try_from(code).ok())
}

pub(super) fn entry_detail(name: &str, input: &Value) -> Option<ToolDetail> {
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
pub(super) fn started_detail(input: &Value) -> Option<ToolDetail> {
    if input["column"].as_str()? != STARTED_COLUMN {
        return None;
    }
    Some(ToolDetail::Started {
        card_id: name_of(input["id"].as_str()?),
    })
}

// Sem limit não há fim do intervalo: a linha não mostra nada. Sem offset, a leitura começa na primeira linha.
pub(super) fn read_range(input: &Value) -> Option<ToolDetail> {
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
pub(super) fn capped_read(detail: Option<ToolDetail>, total: Option<u32>) -> Option<ToolDetail> {
    match (detail, total) {
        (Some(ToolDetail::Read { from, to }), Some(total)) => {
            (from <= total).then_some(ToolDetail::Read {
                from,
                to: to.min(total),
            })
        }
        (detail, _) => detail,
    }
}

pub(super) fn total_lines(outcome: &Value) -> Option<u32> {
    u32::try_from(outcome["file"]["totalLines"].as_u64()?).ok()
}

pub(super) fn result_detail(name: &str, outcome: &Value) -> Option<ToolDetail> {
    match name.to_ascii_lowercase().as_str() {
        "glob" => found(outcome),
        "taskcreate" => Some(ToolDetail::Created {
            id: outcome["task"]["id"].as_str().map(str::to_string),
        }),
        _ => None,
    }
}

pub(super) fn found(outcome: &Value) -> Option<ToolDetail> {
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
