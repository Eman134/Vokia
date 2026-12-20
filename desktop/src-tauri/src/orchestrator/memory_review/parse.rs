use serde::{Deserialize, Serialize};

use super::skills::is_valid_skill_slug;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedMemoryOp {
    pub op: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub fact: Option<String>,
    #[serde(default)]
    pub rationale: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedSkillSuggestion {
    pub op: String,
    pub slug: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    pub content: String,
    #[serde(default)]
    pub rationale: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ParsedReviewOutput {
    #[serde(default)]
    pub memories: Vec<ParsedMemoryOp>,
    #[serde(default)]
    pub skill: Option<ParsedSkillSuggestion>,
}

/// Strict JSON parser for the Basic model's learning review output.
pub fn parse_review_response(raw: &str) -> Result<ParsedReviewOutput, String> {
    let trimmed = raw.trim();
    let json_slice = if let Some(stripped) = strip_json_fence(trimmed) {
        stripped
    } else if trimmed.starts_with('{') && trimmed.ends_with('}') {
        trimmed
    } else {
        return Err("Resposta fora do formato JSON estrito.".to_string());
    };

    let parsed: ParsedReviewOutput = serde_json::from_str(json_slice)
        .map_err(|err| format!("JSON inválido na revisão de memória: {err}"))?;

    for mem in &parsed.memories {
        match mem.op.trim().to_ascii_lowercase().as_str() {
            "add" => {
                if mem.fact.as_deref().map(str::trim).unwrap_or("").is_empty() {
                    return Err("Operação 'add' sem 'fact'.".to_string());
                }
            }
            "update" => {
                if mem.id.as_deref().map(str::trim).unwrap_or("").is_empty()
                    || mem.fact.as_deref().map(str::trim).unwrap_or("").is_empty()
                {
                    return Err("Operação 'update' exige 'id' e 'fact'.".to_string());
                }
            }
            "forget" => {
                if mem.id.as_deref().map(str::trim).unwrap_or("").is_empty() {
                    return Err("Operação 'forget' exige 'id'.".to_string());
                }
            }
            other => return Err(format!("Operação de memória inválida: {other}")),
        }
    }

    if let Some(skill) = &parsed.skill {
        let op = skill.op.trim().to_ascii_lowercase();
        if op != "create" && op != "update" {
            return Err(format!("Operação de skill inválida: {op}"));
        }
        if !is_valid_skill_slug(&skill.slug) {
            return Err(format!("Slug de skill inválido: {}", skill.slug));
        }
        if skill.content.trim().is_empty() {
            return Err("Conteúdo de SKILL.md vazio.".to_string());
        }
    }

    Ok(parsed)
}

pub(super) fn strip_json_fence(trimmed: &str) -> Option<&str> {
    if !trimmed.starts_with("```") {
        return None;
    }
    let after_open = trimmed.strip_prefix("```json").or_else(|| trimmed.strip_prefix("```"))?;
    let body = after_open.trim_start_matches(['\r', '\n']);
    let end = body.rfind("```")?;
    Some(body[..end].trim())
}
