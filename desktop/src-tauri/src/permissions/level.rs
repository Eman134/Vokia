use serde::Serialize;

// A ordem vai do mais livre ao mais restrito.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionLevel {
    Liberado,
    Edicao,
    Leitura,
}

impl PermissionLevel {
    pub fn most_restrictive(self, other: Self) -> Self {
        self.max(other)
    }

    // Em Edição e Liberado quem decide cada comando é a allowlist e o modo de execução, não o nível.
    pub fn allows_commands(self) -> bool {
        self != PermissionLevel::Leitura
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "liberado" => Some(PermissionLevel::Liberado),
            "edicao" => Some(PermissionLevel::Edicao),
            "leitura" => Some(PermissionLevel::Leitura),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            PermissionLevel::Liberado => "liberado",
            PermissionLevel::Edicao => "edicao",
            PermissionLevel::Leitura => "leitura",
        }
    }
}
