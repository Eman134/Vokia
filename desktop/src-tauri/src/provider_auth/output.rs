pub fn extract_first_url(text: &str) -> Option<String> {
    for token in text.split_whitespace() {
        let trimmed =
            token.trim_matches(|ch: char| matches!(ch, '"' | '\'' | '(' | ')' | ',' | '.'));
        if trimmed.starts_with("https://") || trimmed.starts_with("http://") {
            return Some(trimmed.to_string());
        }
    }
    None
}

pub fn extract_device_code(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    let has_code_hint = lower.contains("code") || lower.contains("código");
    for token in text.split_whitespace() {
        let clean = token.trim_matches(|ch: char| {
            matches!(
                ch,
                '"' | '\'' | '(' | ')' | ',' | '.' | ':' | ';' | '[' | ']'
            )
        });
        // Padrão clássico de device code: XXXX-YYYY (4+ chars alfanuméricos maiúsculos com hífen)
        if let Some((left, right)) = clean.split_once('-') {
            if (3..=6).contains(&left.len())
                && (3..=6).contains(&right.len())
                && left
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
                && right
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            {
                return Some(clean.to_string());
            }
        }
        if has_code_hint
            && (6..=12).contains(&clean.len())
            && clean
                .chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit())
            && clean.chars().any(|c| c.is_ascii_digit())
        {
            return Some(clean.to_string());
        }
    }
    None
}
