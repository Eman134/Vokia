#[cfg(windows)]
use super::command::CREATE_NO_WINDOW;

#[cfg(not(windows))]
const AGENT_NICENESS: &str = "5";

// Os filhos herdam a prioridade: builds e testes dos agentes usam toda a CPU livre, mas cedem ao que o usuário faz.
#[cfg(windows)]
pub const AGENT_CREATION_FLAGS: u32 =
    CREATE_NO_WINDOW | windows_sys::Win32::System::Threading::BELOW_NORMAL_PRIORITY_CLASS;

/// Rebaixa um processo de agente já iniciado, para quem não controla as flags de criação (PTY e Unix).
/// É só uma preferência de agendamento: falhar não impede o agente de trabalhar.
#[cfg(windows)]
pub fn lower_priority(pid: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, SetPriorityClass, BELOW_NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION,
    };

    // SAFETY: o handle só é usado quando não nulo e é fechado uma única vez.
    unsafe {
        let process = OpenProcess(PROCESS_SET_INFORMATION, 0, pid);
        if !process.is_null() {
            SetPriorityClass(process, BELOW_NORMAL_PRIORITY_CLASS);
            CloseHandle(process);
        }
    }
}

#[cfg(not(windows))]
pub fn lower_priority(pid: u32) {
    let _ = std::process::Command::new("renice")
        .args(["-n", AGENT_NICENESS, "-p", &pid.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}
