use std::io;
use std::path::Path;

use super::build_quota::build_quota_env;
#[cfg(not(windows))]
use super::priority::lower_priority;
#[cfg(windows)]
use super::priority::AGENT_CREATION_FLAGS;
use super::shim::resolve_direct_executable;

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// Nomes estáveis para quem lê e escreve nos processos; hoje são os do tokio, com pipes padrão.
pub type SilentChild = tokio::process::Child;
pub type SilentChildStdin = tokio::process::ChildStdin;
pub type SilentChildStdout = tokio::process::ChildStdout;
pub type SilentChildStderr = tokio::process::ChildStderr;

/// Configura um `tokio::process::Command` resolvendo shims e aplicando `CREATE_NO_WINDOW`.
pub fn configure_tokio_command(program: &Path) -> tokio::process::Command {
    let resolved = resolve_direct_executable(program);
    let mut command = tokio::process::Command::new(&resolved.program);
    command.args(&resolved.prefix_args);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    // Grupo próprio: `kill_process_tree` alcança também os netos reparentados.
    #[cfg(unix)]
    command.process_group(0);
    command
}

/// Configura um `std::process::Command` resolvendo shims e aplicando `CREATE_NO_WINDOW`.
pub fn configure_std_command(program: &Path) -> std::process::Command {
    let resolved = resolve_direct_executable(program);
    let mut command = std::process::Command::new(&resolved.program);
    command.args(&resolved.prefix_args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    command
}

/// Inicia um processo de agente com stdin, stdout e stderr em pipe e, no Windows, sem janela de console.
pub fn spawn_silent(mut command: tokio::process::Command) -> io::Result<SilentChild> {
    command
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    spawn_for_agent(&mut command)
}

/// Põe os builds que o comando iniciar na cota comum dos agentes.
pub fn share_build_quota(command: &mut tokio::process::Command) {
    if let Some((key, value)) = build_quota_env() {
        command.env(key, value);
    }
}

/// Inicia um comando a serviço de um agente: prioridade abaixo do normal e builds na cota comum.
pub fn spawn_for_agent(command: &mut tokio::process::Command) -> io::Result<SilentChild> {
    share_build_quota(command);
    #[cfg(windows)]
    command.creation_flags(AGENT_CREATION_FLAGS);
    #[cfg(unix)]
    command.process_group(0);
    let child = command.spawn()?;
    #[cfg(not(windows))]
    if let Some(pid) = child.id() {
        lower_priority(pid);
    }
    Ok(child)
}
