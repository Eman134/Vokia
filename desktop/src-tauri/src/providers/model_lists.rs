
pub fn parse_models_lines(output: &str) -> Vec<String> {
    let mut models = Vec::new();
    for raw in output.lines() {
        let trimmed = raw.trim();
        if trimmed.is_empty()
            || trimmed.starts_with('#')
            || trimmed.starts_with("---")
            || trimmed.starts_with("===")
            || trimmed.ends_with(':')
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

pub fn parse_codex_models_cache(json_text: &str) -> Result<Vec<String>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json_text).map_err(|error| format!("JSON inválido: {error}"))?;
    let items = if let Some(array) = value.as_array() {
        array
    } else if let Some(array) = value.get("models").and_then(|v| v.as_array()) {
        array
    } else if let Some(array) = value.get("data").and_then(|v| v.as_array()) {
        array
    } else {
        return Err("Formato de models_cache.json sem array de modelos.".to_string());
    };
    Ok(extract_model_ids(items))
}

pub fn parse_json_models(json_text: &str, json_path: Option<&str>) -> Result<Vec<String>, String> {
    let value: serde_json::Value =
        serde_json::from_str(json_text).map_err(|error| format!("JSON inválido: {error}"))?;
    let mut current = &value;
    if let Some(path) = json_path.filter(|p| !p.trim().is_empty()) {
        for segment in path.split('.') {
            current = current
                .get(segment)
                .ok_or_else(|| format!("Caminho JSON '{path}' não encontrado."))?;
        }
    }
    let items = current
        .as_array()
        .ok_or_else(|| "Resposta JSON não contém um array de modelos.".to_string())?;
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
