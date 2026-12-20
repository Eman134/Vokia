use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MemoryCategory {
    Decision,
    Architecture,
    Convention,
    Domain,
    Pitfall,
    Preference,
}

impl MemoryCategory {
    pub const ALL: [Self; 6] = [
        Self::Decision,
        Self::Architecture,
        Self::Convention,
        Self::Domain,
        Self::Pitfall,
        Self::Preference,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Decision => "decision",
            Self::Architecture => "architecture",
            Self::Convention => "convention",
            Self::Domain => "domain",
            Self::Pitfall => "pitfall",
            Self::Preference => "preference",
        }
    }

    // Aceita também os rótulos em português que agentes já usam em `memory_graph_save`.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "decision" | "decisao" | "decisão" => Some(Self::Decision),
            "architecture" | "arquitetura" | "macro" | "mapa-arquivos" => Some(Self::Architecture),
            "convention" | "convencao" | "convenção" => Some(Self::Convention),
            "domain" | "dominio" | "domínio" => Some(Self::Domain),
            "pitfall" | "armadilha" => Some(Self::Pitfall),
            "preference" | "preferencia" | "preferência" => Some(Self::Preference),
            _ => None,
        }
    }

    pub fn infer(source: &str, fact: &str) -> Self {
        if let Some(from_source) = Self::parse(source) {
            return from_source;
        }
        let fact_l = fact.to_lowercase();
        let has = |words: &[&str]| words.iter().any(|w| fact_l.contains(w));
        if has(&["decidimos", "decidiu", "decisão", "decision", "optamos", "escolhemos", "adotamos"]) {
            Self::Decision
        } else if has(&["armadilha", "cuidado", "nunca ", "pitfall", "gotcha", "evite"]) {
            Self::Pitfall
        } else if has(&["prefiro", "preferência", "prefere", "preference"]) {
            Self::Preference
        } else if has(&["sempre ", "padrão", "convenção", "convention", "naming"]) {
            Self::Convention
        } else if has(&["arquitetura", "módulo", "camada", "architecture", "src-tauri", "orquestra"]) {
            Self::Architecture
        } else {
            Self::Domain
        }
    }
}

pub fn category_or_infer(raw: Option<&str>, source: &str, fact: &str) -> MemoryCategory {
    raw.and_then(MemoryCategory::parse)
        .unwrap_or_else(|| MemoryCategory::infer(source, fact))
}
