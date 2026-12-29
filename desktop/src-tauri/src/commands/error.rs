use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

const ERROR_PATTERNS: &[(&str, &[&str])] = &[
    (
        "UI_ONLY",
        &[
            "exclusivo da interface gráfica",
            "exclusive to the graphical interface",
            "ui-only",
        ],
    ),
    (
        "USER_ONLY",
        &[
            "restrito ao usuário",
            "só o usuário",
            "só o coordenador",
            "restricted to the user",
            "only the coordinator",
            "user-only",
        ],
    ),
    (
        "FORBIDDEN_PROJECT",
        &[
            "acesso negado",
            "projeto vinculado",
            "access denied",
            "bound project",
        ],
    ),
    (
        "INVALID_ARGS",
        &[
            "argumentos inválidos",
            "obrigatório",
            "obrigatória",
            "invalid arguments",
            "is required",
            "confirmation required",
        ],
    ),
    (
        "NOT_FOUND",
        &[
            "não encontrad",
            "não existe",
            "sem despacho registrado",
            "comando desconhecido",
            "not found",
            "does not exist",
            "no registered dispatch handler",
            "unknown command",
        ],
    ),
    (
        "BUSY",
        &[
            "ocupad",
            "em andamento",
            "busy",
            "in progress",
        ],
    ),
];

impl CommandError {
    pub fn classify_message(message: impl Into<String>) -> Self {
        let message = message.into();
        let lower = message.to_lowercase();
        let code = ERROR_PATTERNS
            .iter()
            .find(|(_, patterns)| patterns.iter().any(|pattern| lower.contains(pattern)))
            .map(|(code, _)| *code)
            .unwrap_or("COMMAND_ERROR");
        Self { code, message }
    }
}

#[cfg(test)]
#[path = "../../tests/command_error_tests.rs"]
mod tests;
