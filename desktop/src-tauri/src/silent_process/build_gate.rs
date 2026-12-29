// Fila de builds pesados (cargo, tauri, vite, tsc etc.) para evitar vários `rustc` competindo por RAM.
// O jobserver em `build_quota.rs` divide CPUs, mas cada `cargo` ainda entra com uma vaga implícita e
// dois `rustc --crate-name vokia` juntos consomem ~3,8 GB de RAM. Aqui limitamos a concorrência pela
// RAM da máquina e pausamos paralelismo extra sob pressão de memória, sem nunca bloquear o primeiro build.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tokio::sync::{OwnedSemaphorePermit, Semaphore};

const GIGABYTE: u64 = 1024 * 1024 * 1024;
const RAM_PER_HEAVY_BUILD_BYTES: u64 = 12 * GIGABYTE;
const MIN_AVAILABLE_RAM_FOR_PARALLEL_BYTES: u64 = 2 * GIGABYTE;
const MAX_HEAVY_BUILD_SLOTS: usize = 4;
const MEMORY_PRESSURE_POLL: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CommandWeight {
    Light,
    HeavyBuild,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemorySnapshot {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

pub struct BuildPermit {
    _permit: OwnedSemaphorePermit,
    active: Arc<AtomicUsize>,
}

impl Drop for BuildPermit {
    fn drop(&mut self) {
        self.active.fetch_sub(1, Ordering::AcqRel);
    }
}

pub struct BuildGate {
    semaphore: Arc<Semaphore>,
    active: Arc<AtomicUsize>,
}

impl BuildGate {
    pub fn with_slots(max_slots: usize) -> Self {
        let clamped = max_slots.clamp(1, MAX_HEAVY_BUILD_SLOTS);
        Self {
            semaphore: Arc::new(Semaphore::new(clamped)),
            active: Arc::new(AtomicUsize::new(0)),
        }
    }

    pub fn from_system() -> Self {
        let total = system_memory().map(|mem| mem.total_bytes);
        Self::with_slots(max_concurrent_heavy_builds(total))
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn active_count(&self) -> usize {
        self.active.load(Ordering::Acquire)
    }

    pub async fn acquire(&self) -> BuildPermit {
        self.acquire_with_memory_probe(system_memory).await
    }

    async fn acquire_with_memory_probe<F>(&self, probe: F) -> BuildPermit
    where
        F: Fn() -> Option<MemorySnapshot>,
    {
        loop {
            let permit = self
                .semaphore
                .clone()
                .acquire_owned()
                .await
                .expect("semáforo global do BuildGate nunca é fechado");
            if !should_defer_for_memory_pressure(self.active.load(Ordering::Acquire), probe()) {
                self.active.fetch_add(1, Ordering::AcqRel);
                return BuildPermit {
                    _permit: permit,
                    active: Arc::clone(&self.active),
                };
            }
            drop(permit);
            tokio::time::sleep(MEMORY_PRESSURE_POLL).await;
        }
    }
}

pub fn global_build_gate() -> &'static BuildGate {
    static GATE: OnceLock<BuildGate> = OnceLock::new();
    GATE.get_or_init(BuildGate::from_system)
}

pub fn max_concurrent_heavy_builds(total_ram_bytes: Option<u64>) -> usize {
    let Some(total) = total_ram_bytes else {
        return 1;
    };
    let slots = (total / RAM_PER_HEAVY_BUILD_BYTES) as usize;
    slots.clamp(1, MAX_HEAVY_BUILD_SLOTS)
}

pub fn should_defer_for_memory_pressure(
    active_builds: usize,
    snapshot: Option<MemorySnapshot>,
) -> bool {
    if active_builds == 0 {
        return false;
    }
    snapshot.is_some_and(|mem| mem.available_bytes < MIN_AVAILABLE_RAM_FOR_PARALLEL_BYTES)
}

const MAX_NESTED_SHELL_DEPTH: u8 = 2;

pub fn classify_command(command: &str) -> CommandWeight {
    classify_with_depth(command, 0)
}

fn classify_with_depth(command: &str, depth: u8) -> CommandWeight {
    if split_shell_segments(command)
        .into_iter()
        .any(|segment| segment_is_heavy_build(segment, depth))
    {
        CommandWeight::HeavyBuild
    } else {
        CommandWeight::Light
    }
}

fn split_shell_segments(command: &str) -> Vec<&str> {
    let mut segments = Vec::new();
    let mut start = 0;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let bytes = command.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let ch = bytes[i] as char;
        if escaped {
            escaped = false;
            i += 1;
            continue;
        }
        if ch == '\\' && quote != Some('\'') {
            escaped = true;
            i += 1;
            continue;
        }
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            }
            i += 1;
            continue;
        }
        if ch == '\'' || ch == '"' {
            quote = Some(ch);
            i += 1;
            continue;
        }
        let sep_len = match ch {
            ';' | '\n' => 1,
            '&' if bytes.get(i + 1) == Some(&b'&') => 2,
            '|' if bytes.get(i + 1) == Some(&b'|') => 2,
            '|' => 1,
            _ => 0,
        };
        if sep_len > 0 {
            segments.push(&command[start..i]);
            i += sep_len;
            start = i;
            continue;
        }
        i += 1;
    }
    segments.push(&command[start..]);
    segments
}

fn segment_is_heavy_build(segment: &str, depth: u8) -> bool {
    let tokens: Vec<String> = shlex::split(segment)
        .unwrap_or_else(|| segment.split_whitespace().map(str::to_string).collect());
    let mut idx = skip_wrappers(&tokens);
    let Some(program) = tokens.get(idx).map(|token| executable_stem(token)) else {
        return false;
    };
    idx += 1;
    let rest = &tokens[idx..];
    match program.as_str() {
        "cargo" => is_heavy_cargo_subcommand(rest),
        "rustc" | "tsc" | "vite" | "tauri" | "esbuild" | "webpack" | "turbo" => true,
        "npx" | "pnpx" | "bunx" => is_heavy_npx_target(rest),
        "npm" | "pnpm" | "yarn" | "bun" => is_heavy_pkg_script(rest),
        "bash" | "sh" => is_e2e_driver_invocation(rest) || nested_shell_is_heavy(rest, "-c", depth),
        "cmd" => nested_shell_is_heavy(rest, "/c", depth),
        "powershell" | "pwsh" => {
            nested_shell_is_heavy(rest, "-command", depth) || nested_shell_is_heavy(rest, "-c", depth)
        }
        _ => false,
    }
}

fn nested_shell_is_heavy(args: &[String], flag: &str, depth: u8) -> bool {
    if depth >= MAX_NESTED_SHELL_DEPTH {
        return false;
    }
    args.windows(2).any(|pair| {
        pair[0].eq_ignore_ascii_case(flag)
            && classify_with_depth(&pair[1], depth + 1) == CommandWeight::HeavyBuild
    })
}

fn skip_wrappers(tokens: &[String]) -> usize {
    let mut idx = 0;
    while let Some(token) = tokens.get(idx) {
        if is_env_assignment(token) {
            idx += 1;
            continue;
        }
        let stem = executable_stem(token);
        if stem == "env" || stem == "time" || stem == "rtk" {
            idx += 1;
            continue;
        }
        if stem == "timeout" {
            idx += 1;
            while tokens.get(idx).is_some_and(|arg| arg.starts_with('-')) {
                idx += 1;
            }
            if tokens.get(idx).is_some() {
                idx += 1;
            }
            continue;
        }
        break;
    }
    idx
}

fn is_env_assignment(token: &str) -> bool {
    let Some((name, _)) = token.split_once('=') else {
        return false;
    };
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn executable_stem(token: &str) -> String {
    let name = token.rsplit(['/', '\\']).next().unwrap_or(token);
    name.trim_end_matches(".exe")
        .trim_end_matches(".cmd")
        .trim_end_matches(".bat")
        .to_ascii_lowercase()
}

fn first_non_flag(args: &[String]) -> Option<&str> {
    args.iter()
        .find(|arg| !arg.starts_with('-') && !arg.starts_with('+'))
        .map(String::as_str)
}

fn is_heavy_cargo_subcommand(args: &[String]) -> bool {
    matches!(
        first_non_flag(args),
        Some("build" | "test" | "check" | "clippy" | "run" | "bench" | "doc" | "nextest" | "tauri")
    )
}

fn is_heavy_npx_target(args: &[String]) -> bool {
    let Some(target) = first_non_flag(args) else {
        return false;
    };
    matches!(
        executable_stem(target).as_str(),
        "tauri" | "vite" | "tsc" | "vue-tsc" | "vitest" | "playwright"
    )
}

fn is_heavy_pkg_script(args: &[String]) -> bool {
    let Some(first) = first_non_flag(args) else {
        return false;
    };
    let script = if first == "run" {
        args.iter()
            .skip_while(|arg| arg.as_str() != "run")
            .skip(1)
            .find(|arg| !arg.starts_with('-'))
            .map(String::as_str)
    } else {
        Some(first)
    };
    matches!(
        script,
        Some("build" | "typecheck" | "test" | "tauri" | "dev" | "check")
    )
}

fn is_e2e_driver_invocation(args: &[String]) -> bool {
    args.iter().any(|arg| {
        let lower = arg.to_ascii_lowercase();
        lower.ends_with("-rodar.sh") || lower.ends_with("suite-rodar.sh")
    })
}

#[cfg(windows)]
pub fn system_memory() -> Option<MemorySnapshot> {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        dwMemoryLoad: 0,
        ullTotalPhys: 0,
        ullAvailPhys: 0,
        ullTotalPageFile: 0,
        ullAvailPageFile: 0,
        ullTotalVirtual: 0,
        ullAvailVirtual: 0,
        ullAvailExtendedVirtual: 0,
    };
    // SAFETY: `status` tem `dwLength` preenchido com o tamanho exato da struct exigido pela Win32 API.
    let ok = unsafe { GlobalMemoryStatusEx(&mut status) };
    (ok != 0 && status.ullTotalPhys > 0).then_some(MemorySnapshot {
        total_bytes: status.ullTotalPhys,
        available_bytes: status.ullAvailPhys,
    })
}

#[cfg(target_os = "linux")]
pub fn system_memory() -> Option<MemorySnapshot> {
    parse_meminfo(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn system_memory() -> Option<MemorySnapshot> {
    None
}

#[cfg(any(target_os = "linux", test))]
fn parse_meminfo(meminfo: &str) -> Option<MemorySnapshot> {
    const KILOBYTE: u64 = 1024;
    let bytes_of = |field: &str| {
        let value = meminfo.lines().find_map(|line| line.strip_prefix(field)?.strip_prefix(':'))?;
        value.split_whitespace().next()?.parse::<u64>().ok()?.checked_mul(KILOBYTE)
    };
    Some(MemorySnapshot {
        total_bytes: bytes_of("MemTotal").filter(|total| *total > 0)?,
        available_bytes: bytes_of("MemAvailable")?,
    })
}

#[cfg(test)]
#[path = "../../tests/build_gate_tests.rs"]
mod tests;
