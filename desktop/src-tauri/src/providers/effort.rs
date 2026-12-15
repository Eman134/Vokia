use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::model::{EffortMode, ModelEffortRule};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReasoningEffortSpec {
    #[serde(default)]
    pub levels: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_level: Option<String>,
    #[serde(default)]
    pub mode: EffortMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub suffix_separator: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub flag_args: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub value_map: BTreeMap<String, String>,
    #[serde(default)]
    pub apply_to_all_models: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_rules: Vec<ModelEffortRule>,
}

// Escala própria do Vokia, igual para todos os provedores; cada provedor declara quais níveis aceita e o resto cai no mais próximo.
pub const EFFORT_LADDER: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
pub(super) const EFFORT_MAX_CHARS: usize = 32;

pub fn normalize_reasoning_effort(raw: Option<&str>) -> Option<String> {
    let trimmed = raw?.trim().to_ascii_lowercase();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.as_str() {
        "maximum" => Some("max".to_string()),
        _ => Some(trimmed),
    }
}

pub fn effort_rank(effort: &str) -> Option<usize> {
    EFFORT_LADDER.iter().position(|known| *known == effort)
}

// Nível pedido que o provedor não aceita vira o aceito mais próximo da escala (empate vai para o menor: custo e segurança).
pub fn nearest_supported_effort(requested: &str, supported: &[String]) -> Option<String> {
    if supported.iter().any(|level| level == requested) {
        return Some(requested.to_string());
    }
    let wanted = effort_rank(requested)?;
    supported
        .iter()
        .filter_map(|level| effort_rank(level).map(|rank| (rank, level)))
        .min_by_key(|(rank, _)| (rank.abs_diff(wanted), *rank))
        .map(|(_, level)| level.clone())
}

pub fn validate_reasoning_effort(raw: Option<&str>) -> Result<Option<String>, String> {
    let Some(normalized) = normalize_reasoning_effort(raw) else {
        return Ok(None);
    };
    if normalized.chars().count() > EFFORT_MAX_CHARS
        || !normalized
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-' || ch == '_')
    {
        return Err(crate::i18n::format(
            crate::i18n::Locale::PtBr,
            "providers.invalidReasoningEffort",
            &[("value", &normalized)],
        ));
    }
    Ok(Some(normalized))
}

impl ReasoningEffortSpec {
    pub fn supported_levels_for(&self, model: &str) -> Vec<String> {
        let lower = model.trim().to_ascii_lowercase();
        for rule in &self.model_rules {
            let pat = rule.pattern.trim().to_ascii_lowercase();
            if !pat.is_empty() && lower.contains(&pat) {
                return rule.levels.clone();
            }
        }
        if self.apply_to_all_models {
            self.levels.clone()
        } else {
            Vec::new()
        }
    }

    pub fn strip_suffix<'a>(&self, model: &'a str) -> (&'a str, Option<String>) {
        let sep = self.suffix_separator.as_deref().unwrap_or("-");
        if let Some((base, suffix)) = model.rsplit_once(sep) {
            let normalized = normalize_reasoning_effort(Some(suffix));
            if let Some(level) = normalized {
                let known = self.levels.iter().any(|l| l == &level)
                    || effort_rank(&level).is_some()
                    || self.value_map.values().any(|v| v.eq_ignore_ascii_case(suffix));
                if known && !base.is_empty() {
                    return (base, Some(level));
                }
            }
        }
        (model, None)
    }

    pub fn map_cli_value<'a>(&'a self, effort: &'a str) -> &'a str {
        self.value_map
            .get(effort)
            .map(String::as_str)
            .unwrap_or(effort)
    }
}
