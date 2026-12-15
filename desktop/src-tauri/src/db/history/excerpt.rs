use serde::Serialize;

pub(super) fn serialized_char_len<T: Serialize>(value: &T) -> usize {
    serde_json::to_string(value)
        .map(|json| json.chars().count())
        .unwrap_or(usize::MAX)
}

pub(super) fn fold_char(ch: char) -> char {
    match ch.to_lowercase().next().unwrap_or(ch) {
        'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ç' => 'c',
        'ñ' => 'n',
        other => other,
    }
}

pub(in crate::db) fn fold_str(input: &str) -> String {
    input.chars().map(fold_char).collect()
}

pub(super) fn build_excerpt(text: &str, raw_query: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.is_empty() || max_chars == 0 {
        return String::new();
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() <= max_chars {
        return trimmed.to_string();
    }

    let folded_chars: Vec<char> = chars.iter().copied().map(fold_char).collect();
    let folded_str: String = folded_chars.iter().collect();

    let query_terms: Vec<String> = raw_query
        .split_whitespace()
        .map(fold_str)
        .filter(|term| !term.is_empty())
        .collect();

    let mut match_char_idx: Option<usize> = None;
    for term in &query_terms {
        if let Some(byte_pos) = folded_str.find(term.as_str()) {
            let char_pos = folded_str[..byte_pos].chars().count();
            if match_char_idx.is_none_or(|best| char_pos < best) {
                match_char_idx = Some(char_pos);
            }
        }
    }

    let Some(center) = match_char_idx else {
        return truncate_chars_with_ellipsis(&chars, max_chars);
    };

    // Janela centrada no primeiro termo encontrado, respeitando exatamente `max_chars` (incluindo reticências).
    let half = max_chars / 2;
    let mut start = center.saturating_sub(half);
    let mut end = (start + max_chars).min(chars.len());
    if end == chars.len() {
        start = end.saturating_sub(max_chars);
    }

    let need_prefix = start > 0;
    let need_suffix = end < chars.len();
    let ellipsis_overhead = usize::from(need_prefix) + usize::from(need_suffix);
    let content_limit = max_chars.saturating_sub(ellipsis_overhead);
    if end.saturating_sub(start) > content_limit {
        let excess = end.saturating_sub(start) - content_limit;
        if need_suffix {
            end = end.saturating_sub(excess);
        } else {
            start = start.saturating_add(excess);
        }
    }

    let mut out = String::with_capacity(max_chars);
    if need_prefix {
        out.push('…');
    }
    for &ch in &chars[start..end] {
        out.push(ch);
    }
    if need_suffix {
        out.push('…');
    }
    out
}

pub(super) fn truncate_chars_with_ellipsis(chars: &[char], max_chars: usize) -> String {
    if chars.len() <= max_chars {
        return chars.iter().collect();
    }
    if max_chars <= 1 {
        return "…".chars().take(max_chars).collect();
    }
    let mut out: String = chars[..max_chars - 1].iter().collect();
    out.push('…');
    out
}
