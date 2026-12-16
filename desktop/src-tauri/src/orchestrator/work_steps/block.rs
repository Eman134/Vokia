use crate::i18n::{self, Locale};

use super::text::{char_len, truncate_chars};
use super::{WORK_STEPS_CLOSE, WORK_STEPS_OPEN};

const CONTINUATION_INDENT: &str = "  ";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FormattedWorkSteps {
    pub block: String,
    pub step_count: usize,
    pub omitted_count: usize,
}

pub(super) fn omitted_line(locale: Locale, count: usize) -> String {
    if count == 1 {
        i18n::text(locale, "orchestrator.workSteps.omittedOne").to_string()
    } else {
        i18n::format(locale, "orchestrator.workSteps.omittedMany", &[("count", &count.to_string())])
    }
}

// Blocos ficam salvos no banco: o aviso pode ter sido escrito em qualquer idioma.
fn parse_omitted_count(line: &str) -> Option<usize> {
    let inner = line.strip_prefix('(')?.strip_suffix(')')?;
    let count = inner.split_whitespace().next()?.parse::<usize>().ok()?;
    Locale::ALL.iter().any(|&locale| omitted_line(locale, count) == line).then_some(count)
}

fn render_block(locale: Locale, steps: &[String], omitted: usize) -> String {
    let mut out = format!("{WORK_STEPS_OPEN}\n");
    if omitted > 0 {
        out.push_str(&omitted_line(locale, omitted));
        out.push('\n');
    }
    out.push_str(&steps.join("\n"));
    out.push('\n');
    out.push_str(WORK_STEPS_CLOSE);
    out
}

// Descarta os passos mais antigos até caber; no limite, mantém só o último, truncado.
pub(super) fn fit_steps(locale: Locale, steps: &[String], already_omitted: usize, max_chars: usize) -> (String, usize) {
    for drop in 0..steps.len() {
        let omitted = already_omitted + drop;
        let candidate = render_block(locale, &steps[drop..], omitted);
        if char_len(&candidate) <= max_chars {
            return (candidate, omitted);
        }
    }
    let omitted = already_omitted + steps.len().saturating_sub(1);
    let notice = if omitted > 0 { format!("{}\n", omitted_line(locale, omitted)) } else { String::new() };
    let overhead = char_len(WORK_STEPS_OPEN) + 1 + char_len(&notice) + 1 + char_len(WORK_STEPS_CLOSE);
    let last = truncate_chars(steps.last().map(String::as_str).unwrap_or(""), max_chars.saturating_sub(overhead));
    (format!("{WORK_STEPS_OPEN}\n{notice}{last}\n{WORK_STEPS_CLOSE}"), omitted)
}

// Recompacta um bloco salvo (até 4.000 chars) para um orçamento menor, preservando os passos recentes.
pub(super) fn trim_block_to_budget(locale: Locale, block: &str, max_chars: usize) -> Option<String> {
    let min_wrapper = char_len(WORK_STEPS_OPEN) + 1 + char_len(WORK_STEPS_CLOSE);
    if max_chars <= min_wrapper {
        return None;
    }
    let mut existing_omitted = 0usize;
    let mut step_lines: Vec<String> = Vec::new();
    for line in block.lines() {
        let trimmed = line.trim();
        if trimmed == WORK_STEPS_OPEN || trimmed == WORK_STEPS_CLOSE || trimmed.is_empty() {
            continue;
        }
        if let Some(count) = parse_omitted_count(trimmed) {
            existing_omitted += count;
            continue;
        }
        match step_lines.last_mut() {
            Some(last) if line.starts_with(CONTINUATION_INDENT) => {
                last.push('\n');
                last.push_str(line);
            }
            _ => step_lines.push(line.to_string()),
        }
    }
    if step_lines.is_empty() {
        return None;
    }
    Some(fit_steps(locale, &step_lines, existing_omitted, max_chars).0)
}
