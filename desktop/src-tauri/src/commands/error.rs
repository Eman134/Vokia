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
            "restricted to the user",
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
            "not found",
            "does not exist",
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
    #[allow(dead_code)]
    pub fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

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
mod tests {
    use super::CommandError;

    #[test]
    fn classifies_known_dispatcher_errors() {
        assert_eq!(
            CommandError::classify_message("Comando exclusivo da interface gráfica").code,
            "UI_ONLY"
        );
        assert_eq!(
            CommandError::classify_message("UI-only command (exclusive to the graphical interface; unavailable via MCP/CLI).").code,
            "UI_ONLY"
        );
        assert_eq!(
            CommandError::classify_message("Comando restrito ao usuário").code,
            "USER_ONLY"
        );
        assert_eq!(
            CommandError::classify_message("User-only command (restricted to the user; unavailable to agents via MCP/CLI); ask the user through the UI.").code,
            "USER_ONLY"
        );
        assert_eq!(
            CommandError::classify_message("Acesso negado: só pode operar no projeto vinculado").code,
            "FORBIDDEN_PROJECT"
        );
        assert_eq!(
            CommandError::classify_message("Access denied: command 'list_backlog' can only operate on the bound project (1), not 2.").code,
            "FORBIDDEN_PROJECT"
        );
        assert_eq!(
            CommandError::classify_message("Argumentos inválidos: missing field").code,
            "INVALID_ARGS"
        );
        assert_eq!(
            CommandError::classify_message("Invalid arguments: missing field").code,
            "INVALID_ARGS"
        );
        assert_eq!(
            CommandError::classify_message("Confirmation required: provide { \"confirm\": true }.").code,
            "INVALID_ARGS"
        );
        assert_eq!(
            CommandError::classify_message("Channel #ops does not exist in this project.").code,
            "NOT_FOUND"
        );
        assert_eq!(
            CommandError::classify_message("A request is in progress; please wait for it to finish.").code,
            "BUSY"
        );
        assert_eq!(
            CommandError::classify_message("Erro inesperado de disco").code,
            "COMMAND_ERROR"
        );
        assert_eq!(
            CommandError::classify_message("Unexpected disk failure").code,
            "COMMAND_ERROR"
        );
    }
}
