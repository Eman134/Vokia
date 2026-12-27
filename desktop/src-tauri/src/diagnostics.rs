use std::fmt::Arguments;
use std::fs::{self, File, OpenOptions};
use std::future::Future;
use std::io::Write;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use crate::provider_env::redact_registered_secrets;

const LOG_FILE: &str = "vokia.log";
const PREVIOUS_LOG_FILE: &str = "vokia.log.1";
const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
const MAX_LINE_CHARS: usize = 2_000;

static LOG: OnceLock<Mutex<LogFile>> = OnceLock::new();

// Falha do backend com destino durável: no app instalado não há console para ler o stderr.
// Só o motivo do erro entra aqui; texto de conversa, prompt e credencial, nunca.
macro_rules! log_warn {
    ($($arg:tt)*) => {
        $crate::diagnostics::record(format_args!($($arg)*))
    };
}
pub(crate) use log_warn;

struct LogFile {
    dir: PathBuf,
    file: File,
    written: u64,
}

impl LogFile {
    fn open(dir: &Path) -> std::io::Result<Self> {
        fs::create_dir_all(dir)?;
        let file = OpenOptions::new().create(true).append(true).open(dir.join(LOG_FILE))?;
        let written = file.metadata()?.len();
        Ok(Self { dir: dir.to_path_buf(), file, written })
    }

    fn append(&mut self, line: &str) -> std::io::Result<()> {
        if self.written >= MAX_LOG_BYTES {
            self.rotate()?;
        }
        self.file.write_all(line.as_bytes())?;
        self.written += line.len() as u64;
        Ok(())
    }

    fn rotate(&mut self) -> std::io::Result<()> {
        fs::copy(self.dir.join(LOG_FILE), self.dir.join(PREVIOUS_LOG_FILE))?;
        // O Windows recusa truncar por um arquivo aberto só para anexar.
        OpenOptions::new().write(true).truncate(true).open(self.dir.join(LOG_FILE))?;
        self.written = 0;
        Ok(())
    }
}

pub(crate) fn start(dir: &Path) {
    match LogFile::open(dir) {
        Ok(log) => {
            let _ = LOG.set(Mutex::new(log));
        }
        Err(error) => eprintln!("{}: {error}", dir.display()),
    }
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // O conteúdo do pânico pode citar dados do usuário: o local basta para achar a causa.
        if let Some(place) = info.location() {
            record(format_args!("panic em {}:{}", place.file(), place.line()));
        }
        default_hook(info);
    }));
}

pub(crate) fn record(message: Arguments<'_>) {
    let line = log_line(&message.to_string());
    eprint!("{line}");
    if let Some(log) = LOG.get() {
        let mut log = log.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = log.append(&line) {
            eprintln!("{LOG_FILE}: {error}");
        }
    }
}

fn log_line(message: &str) -> String {
    let safe = redact_registered_secrets(message);
    let text: String = safe
        .chars()
        .take(MAX_LINE_CHARS)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    format!("{} {text}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"))
}

// Um pânico numa rodada não pode encerrar o laço de fundo: ele é registrado e a próxima rodada segue.
pub(crate) fn guard_step(name: &str, step: impl FnOnce()) {
    if catch_unwind(AssertUnwindSafe(step)).is_err() {
        log_warn!("[{name}] rodada interrompida por pânico; o laço continua");
    }
}

pub(crate) async fn guard_task(name: &str, step: impl Future<Output = ()> + Send + 'static) {
    if let Err(error) = tauri::async_runtime::spawn(step).await {
        log_warn!("[{name}] rodada interrompida; o laço continua: {error}");
    }
}

#[cfg(test)]
#[path = "../tests/diagnostics_tests.rs"]
mod tests;
