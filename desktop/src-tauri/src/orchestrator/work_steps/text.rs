use crate::i18n::{self, Locale};

const ELLIPSIS: &str = "…";
const MIN_MARKER_CONTENT_CHARS: usize = 4;
const MIN_TRUNCATED_LINE_CHARS: usize = 16;
// 60% do espaço vai para o início, onde costuma estar o pedido; o resto para o fim.
const HEAD_SHARE_NUMERATOR: usize = 3;
const HEAD_SHARE_DENOMINATOR: usize = 5;

pub(super) fn char_len(text: &str) -> usize {
    text.chars().count()
}

pub(super) fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn truncate_chars(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    if char_len(text) <= max_chars {
        return text.to_string();
    }
    if max_chars == 1 {
        return ELLIPSIS.to_string();
    }
    let mut out: String = text.chars().take(max_chars - 1).collect();
    out.push_str(ELLIPSIS);
    out
}

pub(super) fn tail_chars(text: &str, max_chars: usize) -> String {
    let total = char_len(text);
    if total <= max_chars {
        return text.to_string();
    }
    text.chars().skip(total - max_chars).collect()
}

pub fn preserve_head_and_tail(locale: Locale, text: &str, max_chars: usize) -> String {
    let total = char_len(text);
    if total <= max_chars {
        return text.to_string();
    }
    let marker = format!("\n{}\n", i18n::text(locale, "orchestrator.handoff.midOmission"));
    let marker_len = char_len(&marker);
    if max_chars <= marker_len + MIN_MARKER_CONTENT_CHARS {
        return truncate_chars(text, max_chars);
    }
    let content_budget = max_chars - marker_len;
    let head_len = content_budget * HEAD_SHARE_NUMERATOR / HEAD_SHARE_DENOMINATOR;
    let tail_len = content_budget.saturating_sub(head_len);
    let head: String = text.chars().take(head_len).collect();
    let tail: String = text.chars().skip(total.saturating_sub(tail_len)).collect();
    format!("{head}{marker}{tail}")
}

// Junta linhas até o orçamento; a primeira que não cabe entra truncada se ainda sobrar espaço útil.
pub(super) fn fit_lines_to_budget(lines: &[String], budget: usize) -> String {
    let mut out = String::new();
    let mut used = 0usize;
    for line in lines {
        let len = char_len(line);
        let sep = usize::from(!out.is_empty());
        let fits = used + sep + len <= budget;
        let remaining = budget.saturating_sub(used + sep);
        if !fits && remaining < MIN_TRUNCATED_LINE_CHARS {
            break;
        }
        if sep == 1 {
            out.push('\n');
        }
        if fits {
            out.push_str(line);
            used += sep + len;
        } else {
            out.push_str(&truncate_chars(line, remaining));
            break;
        }
    }
    out
}
