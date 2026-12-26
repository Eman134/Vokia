use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use serde_json::Value;

const TAIL_BYTES: u64 = 256 * 1024;
// Ferramentas que deixam a sessão com algo a fazer depois do fim do turno: fechar o processo cancelaria.
const WAKING_TOOLS: &[&str] = &["ScheduleWakeup", "Monitor"];
// O agendamento recorrente é criado uma vez e pode ter ficado muito atrás do fim do arquivo.
const RECURRING_TOOL_MARK: &str = "\"name\":\"CronCreate\"";
const INTERRUPTED_PREFIX: &str = "[Request interrupted by user";
// Comandos locais (/model, /clear) entram como mensagem do usuário, mas não pedem resposta.
const LOCAL_COMMAND_PREFIXES: &[&str] = &["<command-name>", "<command-message>", "<local-command"];

/// O último turno gravado terminou e nada no trecho recente mantém a sessão trabalhando sozinha.
pub(super) fn is_settled(path: &Path) -> bool {
    let Some(entries) = read_tail(path) else {
        return false;
    };
    if entries.iter().any(leaves_work_behind) {
        return false;
    }
    entries.iter().rev().find_map(turn_state).unwrap_or(false) && !has_recurring_schedule(path)
}

fn has_recurring_schedule(path: &Path) -> bool {
    let Ok(file) = File::open(path) else {
        return true;
    };
    BufReader::new(file)
        .lines()
        .any(|line| line.map_or(true, |line| line.contains(RECURRING_TOOL_MARK)))
}

fn read_tail(path: &Path) -> Option<Vec<Value>> {
    let mut file = File::open(path).ok()?;
    let size = file.metadata().ok()?.len();
    let start = size.saturating_sub(TAIL_BYTES);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    // Começando no meio do arquivo, a primeira linha está cortada.
    let lines = text.lines().skip(usize::from(start > 0));
    Some(lines.filter_map(|line| serde_json::from_str(line).ok()).collect())
}

fn blocks(entry: &Value) -> impl Iterator<Item = &Value> {
    entry.pointer("/message/content").and_then(Value::as_array).into_iter().flatten()
}

fn tool_uses(entry: &Value) -> impl Iterator<Item = &Value> {
    blocks(entry).filter(|block| block["type"] == "tool_use")
}

fn leaves_work_behind(entry: &Value) -> bool {
    tool_uses(entry).any(|tool| {
        tool["name"].as_str().is_some_and(|name| WAKING_TOOLS.contains(&name))
            || tool.pointer("/input/run_in_background") == Some(&Value::Bool(true))
    })
}

// `None` para linhas que não dizem de quem é a vez.
fn turn_state(entry: &Value) -> Option<bool> {
    if entry["isSidechain"] == true {
        return None;
    }
    match entry["type"].as_str()? {
        "assistant" => Some(entry.pointer("/message/stop_reason")? != "tool_use" && tool_uses(entry).next().is_none()),
        "user" if entry["isMeta"] == true => None,
        "user" => {
            let text = entry
                .pointer("/message/content")
                .and_then(Value::as_str)
                .or_else(|| blocks(entry).find_map(|block| block["text"].as_str()))
                .unwrap_or_default();
            if LOCAL_COMMAND_PREFIXES.iter().any(|prefix| text.starts_with(prefix)) {
                return None;
            }
            Some(text.starts_with(INTERRUPTED_PREFIX))
        }
        _ => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/claude_transcript_tests.rs"]
mod tests;
