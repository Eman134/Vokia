use serde::{Deserialize, Serialize};

// Estilo de execução do projeto: define quanto do que os agentes pedem passa sem perguntar ao usuário.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExecutionMode {
    Manual,
    #[serde(rename = "planejamento", alias = "planning")]
    Planning,
    #[default]
    Auto,
    Bypass,
}

impl ExecutionMode {
    // Cada modo pode exigir flags distintas de sandbox/allowedTools na CLI (ex.: Manual não pré-aprova Edit/Write).
    pub fn session_mode(self) -> Self {
        self
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ExecutionMode::Planning => "planejamento",
            ExecutionMode::Manual => "manual",
            ExecutionMode::Auto => "auto",
            ExecutionMode::Bypass => "bypass",
        }
    }
}
