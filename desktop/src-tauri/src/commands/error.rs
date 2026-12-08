use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub code: &'static str,
    pub message: String,
}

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
        let code = if lower.contains("exclusivo da interface gráfica") {
            "UI_ONLY"
        } else if lower.contains("restrito ao usuário") || lower.contains("só o usuário") {
            "USER_ONLY"
        } else if lower.contains("acesso negado") || lower.contains("projeto vinculado") {
            "FORBIDDEN_PROJECT"
        } else if lower.contains("argumentos inválidos") || lower.contains("obrigatório") {
            "INVALID_ARGS"
        } else if lower.contains("não encontrad") || lower.contains("não existe") {
            "NOT_FOUND"
        } else if lower.contains("ocupad") || lower.contains("em andamento") {
            "BUSY"
        } else {
            "COMMAND_ERROR"
        };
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
            CommandError::classify_message("Comando restrito ao usuário").code,
            "USER_ONLY"
        );
        assert_eq!(
            CommandError::classify_message("Acesso negado: só pode operar no projeto vinculado").code,
            "FORBIDDEN_PROJECT"
        );
        assert_eq!(
            CommandError::classify_message("Argumentos inválidos: missing field").code,
            "INVALID_ARGS"
        );
        assert_eq!(
            CommandError::classify_message("Erro inesperado de disco").code,
            "COMMAND_ERROR"
        );
    }
}
