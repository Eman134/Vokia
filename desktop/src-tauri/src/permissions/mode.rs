use serde::{Deserialize, Serialize};

use super::level::PermissionLevel;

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
    // Liberado desliga os pedidos de aprovação das CLIs: só o bypass pode, senão o PermissionGate não seria consultado.
    pub fn access_level(self) -> PermissionLevel {
        match self {
            ExecutionMode::Planning => PermissionLevel::Leitura,
            ExecutionMode::Manual | ExecutionMode::Auto => PermissionLevel::Edicao,
            ExecutionMode::Bypass => PermissionLevel::Liberado,
        }
    }
}
