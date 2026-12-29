use std::process::Stdio;

// Encerra o processo e seus filhos (as ferramentas que o claude lança) sem depender do drop do LiveSession.
#[cfg(windows)]
pub fn kill_process_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    // Falha quando o processo já saiu, que é o resultado desejado.
    let _ = std::process::Command::new("taskkill")
        .args(["/PID", &pid.to_string(), "/T", "/F"])
        .stdin(Stdio::null())
        .creation_flags(crate::silent_process::CREATE_NO_WINDOW)
        .output();
}

// Sem o `--`, o `kill` do procps 3.3 (Ubuntu 22.04) lê `-<pgid>` como `-1` e sinaliza todos os processos do usuário.
#[cfg(not(windows))]
fn group_signal(signal: &str, pid: u32) -> std::process::Command {
    let mut command = std::process::Command::new("kill");
    command
        .args([signal, "--", &format!("-{pid}")])
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    command
}

/// Pede o encerramento (`SIGTERM`) ao grupo de processos liderado por `pid`.
#[cfg(not(windows))]
pub fn terminate_process_group(pid: u32) {
    // `-0` e `-1` atingiriam o grupo do próprio app ou todos os processos do usuário.
    if pid > 1 {
        let _ = group_signal("-TERM", pid).output();
    }
}

// O grupo alcança os netos já reparentados; a lista de descendentes alcança os que abriram grupo próprio.
#[cfg(not(windows))]
pub fn kill_process_tree(pid: u32) {
    if pid <= 1 {
        return;
    }
    let descendants = descendants_of(&snapshot_processes(), pid, usize::MAX);
    let _ = group_signal("-KILL", pid)
        .arg(pid.to_string())
        .args(descendants.iter().map(|process| process.pid.to_string()))
        .output();
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessChildInfo {
    pub pid: u32,
    pub parent_pid: u32,
    pub name: String,
}

pub const MAX_DESCENDANT_PROCESSES: usize = 24;

/// Lista processos filhos (e descendentes) ativos a partir de `root_pid` em ordem BFS.
pub fn list_descendant_processes(root_pid: u32) -> Vec<ProcessChildInfo> {
    if root_pid == 0 {
        return Vec::new();
    }
    descendants_of(&snapshot_processes(), root_pid, MAX_DESCENDANT_PROCESSES)
}

fn descendants_of(all: &[ProcessChildInfo], root_pid: u32, limit: usize) -> Vec<ProcessChildInfo> {
    let mut result = Vec::new();
    let mut queue = std::collections::VecDeque::from([root_pid]);
    let mut seen = std::collections::HashSet::from([root_pid]);
    while let Some(parent) = queue.pop_front() {
        for proc_info in all {
            if proc_info.parent_pid == parent && seen.insert(proc_info.pid) {
                result.push(proc_info.clone());
                if result.len() >= limit {
                    return result;
                }
                queue.push_back(proc_info.pid);
            }
        }
    }
    result
}

/// Verifica se existe algum processo filho ativo descendente de `pid`.
/// Usado para não encerrar por ociosidade quando a CLI está aguardando testes ou builds longos.
pub fn has_active_child_process(pid: u32) -> bool {
    !list_descendant_processes(pid).is_empty()
}

/// Instante de criação do processo, em ms desde a época Unix.
#[cfg(windows)]
pub fn process_started_at_ms(pid: u32) -> Option<u64> {
    use windows_sys::Win32::Foundation::{CloseHandle, FILETIME};
    use windows_sys::Win32::System::Threading::{
        GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    // FILETIME conta intervalos de 100 ns desde 1601.
    const TICKS_PER_MS: u64 = 10_000;
    const UNIX_EPOCH_MS: u64 = 11_644_473_600_000;

    let mut created = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let (mut exited, mut kernel, mut user) = (created, created, created);
    // SAFETY: os ponteiros são de variáveis locais vivas; o handle só é usado quando não nulo e fechado uma vez.
    let read = unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let read = GetProcessTimes(process, &mut created, &mut exited, &mut kernel, &mut user);
        CloseHandle(process);
        read
    };
    let ticks = (u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime);
    (read != 0).then(|| (ticks / TICKS_PER_MS).saturating_sub(UNIX_EPOCH_MS))
}

/// Instante de criação do processo, em ms desde a época Unix (precisão de segundos do `ps`).
#[cfg(not(windows))]
pub fn process_started_at_ms(pid: u32) -> Option<u64> {
    let output = std::process::Command::new("ps")
        .args(["-o", "lstart=", "-p", &pid.to_string()])
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let started = String::from_utf8_lossy(&output.stdout).split_whitespace().collect::<Vec<_>>().join(" ");
    let local = chrono::NaiveDateTime::parse_from_str(&started, "%a %b %d %H:%M:%S %Y").ok()?;
    let started = local.and_local_timezone(chrono::Local).earliest()?;
    u64::try_from(started.timestamp_millis()).ok()
}

/// Algum processo da máquina tem um destes nomes de executável.
#[cfg(windows)]
pub fn is_any_process_running(names: &[&str]) -> bool {
    snapshot_processes()
        .iter()
        .any(|process| names.iter().any(|name| process.name.eq_ignore_ascii_case(name)))
}

fn snapshot_processes() -> Vec<ProcessChildInfo> {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{
            CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
            TH32CS_SNAPPROCESS,
        };

        // SAFETY: chamada Win32 padrão sobre snapshot de processos; `entry.dwSize` é inicializado antes do uso.
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE {
                return Vec::new();
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
            let mut list = Vec::new();
            if Process32FirstW(snapshot, &mut entry) != 0 {
                loop {
                    let len = entry
                        .szExeFile
                        .iter()
                        .position(|&c| c == 0)
                        .unwrap_or(entry.szExeFile.len());
                    let name = String::from_utf16_lossy(&entry.szExeFile[..len]);
                    if !name.eq_ignore_ascii_case("conhost.exe") {
                        list.push(ProcessChildInfo {
                            pid: entry.th32ProcessID,
                            parent_pid: entry.th32ParentProcessID,
                            name,
                        });
                    }
                    if Process32NextW(snapshot, &mut entry) == 0 {
                        break;
                    }
                }
            }
            CloseHandle(snapshot);
            list
        }
    }
    #[cfg(not(windows))]
    {
        let Ok(output) = std::process::Command::new("ps")
            .args(["-eo", "pid=,ppid=,comm="])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
        else {
            return Vec::new();
        };
        if !output.status.success() {
            return Vec::new();
        }
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .filter_map(|line| {
                let mut parts = line.split_whitespace();
                let pid = parts.next()?.parse::<u32>().ok()?;
                let parent_pid = parts.next()?.parse::<u32>().ok()?;
                let name = parts.collect::<Vec<_>>().join(" ");
                if name.is_empty() {
                    return None;
                }
                Some(ProcessChildInfo {
                    pid,
                    parent_pid,
                    name,
                })
            })
            .collect()
    }
}

#[cfg(all(test, unix))]
#[path = "../../tests/process_tree_tests.rs"]
mod tests;
