use std::time::Duration;

// Quem espera por fora precisa esperar mais do que quem espera por dentro: uma chamada de ferramenta pode aguardar a
// aprovação do usuário e só então rodar. Se um cliente desiste antes, o trabalho termina sem ninguém para receber.
pub const PERMISSION_WAIT_LIMIT: Duration = Duration::from_secs(300);
pub const SHELL_MAX_TIMEOUT: Duration = Duration::from_secs(600);
const SLACK_SECS: u64 = 30;
pub const TOOL_CALL_LIMIT: Duration =
    Duration::from_secs(PERMISSION_WAIT_LIMIT.as_secs() + SHELL_MAX_TIMEOUT.as_secs() + SLACK_SECS);
// A CLI do agente fica muda durante a chamada de ferramenta.
pub const AGENT_SILENCE_LIMIT: Duration = Duration::from_secs(TOOL_CALL_LIMIT.as_secs() + SLACK_SECS);
