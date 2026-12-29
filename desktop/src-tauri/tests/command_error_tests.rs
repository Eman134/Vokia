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
        CommandError::classify_message("O comando 'set_setting' é administrativo e só o coordenador o executa. Seu escopo de comandos: search.").code,
        "USER_ONLY"
    );
    assert_eq!(
        CommandError::classify_message("Command 'set_setting' is administrative and only the coordinator runs it. Your command scope: search.").code,
        "USER_ONLY"
    );
    assert_eq!(
        CommandError::classify_message("Comando sem despacho registrado: foo_bar").code,
        "NOT_FOUND"
    );
    assert_eq!(
        CommandError::classify_message("Command has no registered dispatch handler: foo_bar").code,
        "NOT_FOUND"
    );
    assert_eq!(
        CommandError::classify_message("comando desconhecido: foo_bar").code,
        "NOT_FOUND"
    );
    assert_eq!(
        CommandError::classify_message("unknown command: foo_bar").code,
        "NOT_FOUND"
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
