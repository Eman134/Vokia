pub(super) fn is_default_room_title(title: &str) -> bool {
    let lower = title.trim().to_lowercase();
    lower.is_empty()
        || lower == "new thread"
        || lower == "nova thread"
        || lower == "nova conversa"
        || lower == "new chat"
}

pub(super) fn extract_thread_title(raw: &str) -> (Option<String>, String) {
    const OPEN: &str = "<thread_title>";
    const CLOSE: &str = "</thread_title>";
    if let Some(start) = raw.find(OPEN) {
        let after_open = start + OPEN.len();
        if let Some(rel_end) = raw[after_open..].find(CLOSE) {
            let end = after_open + rel_end;
            let title = raw[after_open..end]
                .trim()
                .trim_matches('"')
                .trim_matches('\'')
                .trim()
                .to_string();
            let mut rest = String::with_capacity(raw.len());
            rest.push_str(&raw[..start]);
            rest.push_str(&raw[end + CLOSE.len()..]);
            let cleaned = rest.trim().to_string();
            let valid_title = (!title.is_empty()).then(|| title.chars().take(72).collect());
            return (
                valid_title,
                if cleaned.is_empty() {
                    raw.to_string()
                } else {
                    cleaned
                },
            );
        }
    }
    (None, raw.to_string())
}

pub(super) fn fallback_title_from_text(text: &str) -> Option<String> {
    let first_line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    let collapsed = first_line.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.is_empty() {
        return None;
    }
    let truncated: String = collapsed.chars().take(48).collect();
    Some(truncated.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::{extract_thread_title, fallback_title_from_text};

    #[test]
    fn extracts_and_strips_thread_title_tag() {
        let raw = "<thread_title>Configurar Blender MCP</thread_title>\nSim, instale o uv primeiro.";
        let (title, body) = extract_thread_title(raw);
        assert_eq!(title.as_deref(), Some("Configurar Blender MCP"));
        assert_eq!(body, "Sim, instale o uv primeiro.");
        assert_eq!(
            fallback_title_from_text("Como instalar Blender MCP no Claude?").as_deref(),
            Some("Como instalar Blender MCP no Claude?")
        );
    }
}
