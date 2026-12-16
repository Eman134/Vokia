
pub fn parse_models_lines(output: &str) -> Vec<String> {
    let mut models = Vec::new();
    for raw in output.lines() {
        if raw.starts_with(char::is_whitespace) {
            continue;
        }
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("---")
            || trimmed.starts_with("===")
            || trimmed.ends_with(':')
            || trimmed.ends_with("...")
            || trimmed.ends_with('.')
        {
            continue;
        }
        if let Some(token) = trimmed.split_whitespace().next() {
            if !token.is_empty() && !models.iter().any(|existing| existing == token) {
                models.push(token.to_string());
            }
        }
    }
    models
}

pub fn parse_claude_initialize_models(json_line: &str) -> Option<Vec<String>> {
    let value: serde_json::Value = serde_json::from_str(json_line.trim()).ok()?;
    if value.get("type").and_then(|v| v.as_str()) != Some("control_response") {
        return None;
    }
    let models_arr = value
        .pointer("/response/response/models")
        .and_then(|v| v.as_array())?;
    let mut out = Vec::with_capacity(models_arr.len());
    for item in models_arr {
        let val = item.get("value").and_then(|v| v.as_str()).map(str::trim);
        let resolved = item
            .get("resolvedModel")
            .and_then(|v| v.as_str())
            .map(str::trim);
        let candidate = match val {
            Some(v) if !v.is_empty() && v != "default" => Some(v),
            _ => resolved.filter(|r| !r.is_empty()),
        };
        if let Some(id) = candidate {
            if !out.iter().any(|existing| existing == id) {
                out.push(id.to_string());
            }
        }
    }
    Some(out)
}

pub fn parse_codex_models_cache(json_text: &str) -> Result<Vec<String>, String> {
    let locale = crate::i18n::Locale::PtBr;
    let value: serde_json::Value = serde_json::from_str(json_text)
        .map_err(|error| crate::i18n::format(locale, "providers.invalidJson", &[("error", &error.to_string())]))?;
    let items = if let Some(array) = value.as_array() {
        array
    } else if let Some(array) = value.get("models").and_then(|v| v.as_array()) {
        array
    } else if let Some(array) = value.get("data").and_then(|v| v.as_array()) {
        array
    } else {
        return Err(crate::i18n::text(locale, "providers.modelsCacheMissingArray").to_string());
    };
    Ok(extract_model_ids(items))
}

pub fn parse_json_models(json_text: &str, json_path: Option<&str>) -> Result<Vec<String>, String> {
    let locale = crate::i18n::Locale::PtBr;
    let value: serde_json::Value = serde_json::from_str(json_text)
        .map_err(|error| crate::i18n::format(locale, "providers.invalidJson", &[("error", &error.to_string())]))?;
    let mut current = &value;
    if let Some(path) = json_path.filter(|p| !p.trim().is_empty()) {
        for segment in path.split('.') {
            current = current
                .get(segment)
                .ok_or_else(|| crate::i18n::format(locale, "providers.jsonPathNotFound", &[("path", path)]))?;
        }
    }
    let items = current
        .as_array()
        .ok_or_else(|| crate::i18n::text(locale, "providers.jsonMissingModelsArray").to_string())?;
    Ok(extract_model_ids(items))
}

pub(super) fn extract_model_ids(items: &[serde_json::Value]) -> Vec<String> {
    let mut models = Vec::new();
    for item in items {
        let candidate = item
            .as_str()
            .or_else(|| item.get("slug").and_then(|v| v.as_str()))
            .or_else(|| item.get("id").and_then(|v| v.as_str()))
            .or_else(|| item.get("name").and_then(|v| v.as_str()));
        if let Some(name) = candidate.map(str::trim).filter(|s| !s.is_empty()) {
            if !models.iter().any(|existing| existing == name) {
                models.push(name.to_string());
            }
        }
    }
    models
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_agy_and_gemini_model_lists_without_noise() {
        let agy_out = "Fetching available models...\ngemini-4-neon-high\tGemini 4 Neon (High)\ngemini-4-hydrogen-medium\tGemini 4 Hydrogen (Medium)\n";
        assert_eq!(
            parse_models_lines(agy_out),
            vec!["gemini-4-neon-high", "gemini-4-hydrogen-medium"]
        );

        let gemini_out = "Loaded cached credentials.\nAvailable Gemini Models:\n\nauto (Auto)\n  Description:   Let Gemini CLI decide\n  Context limit: 1.048.576 input tokens\n\ngemini-2.5-pro (gemini-2.5-pro)\n  Context limit: 1.048.576 input tokens\n";
        assert_eq!(
            parse_models_lines(gemini_out),
            vec!["auto", "gemini-2.5-pro"]
        );
    }

    #[test]
    fn parses_claude_initialize_control_response() {
        let line = r#"{"type":"control_response","response":{"subtype":"success","request_id":"vokia-init","response":{"models":[{"value":"default","resolvedModel":"claude-sonnet-5-5"},{"value":"haiku","resolvedModel":"claude-haiku-5-5"},{"value":"opus","resolvedModel":"claude-opus-5-5"}]}}}"#;
        assert_eq!(
            parse_claude_initialize_models(line),
            Some(vec![
                "claude-sonnet-5-5".to_string(),
                "haiku".to_string(),
                "opus".to_string(),
            ])
        );
    }
}
