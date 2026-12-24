// Um `Drop` por teste não basta: no Windows a pasta não sai enquanto o SQLite do próprio processo está aberto.
// Por isso as pastas ficam sob uma raiz por execução, e outro processo a apaga quando este termina.
use std::fs::{self, File, TryLockError};
use std::io::{ErrorKind, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const RUNS_DIR: &str = "vokia-tests";
const LOCK_EXTENSION: &str = "lock";
const JANITOR_TEST: &str = "test_dirs::janitor";
const JANITOR_LOCK_ENV: &str = "VOKIA_TEST_JANITOR_LOCK";
const ABORTED_RUN_TEST: &str = "test_dirs::aborted_run";
const ABORTED_RUN_ENV: &str = "VOKIA_TEST_ABORTED_RUN_REPORT";
const REMOVAL_TIMEOUT: Duration = Duration::from_secs(20);
const RETRY_INTERVAL: Duration = Duration::from_millis(200);

struct Run {
    root: PathBuf,
    // A trava dura até o processo morrer, inclusive por aborto; o conteúdo lista as pastas externas da execução.
    lock: File,
}

static RUN: OnceLock<Run> = OnceLock::new();

pub(crate) fn temp_dir() -> PathBuf {
    current_run().root.clone()
}

// Para pastas que o app de teste cria fora da raiz da execução, como as de %APPDATA%.
pub(crate) fn remove_after_run(dir: &Path) {
    let line = format!("{}\n", dir.display());
    (&current_run().lock)
        .write_all(line.as_bytes())
        .expect("a pasta externa deveria ser registrada para limpeza");
}

fn current_run() -> &'static Run {
    RUN.get_or_init(|| {
        let started = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("relógio posterior a 1970")
            .as_millis();
        let runs = std::env::temp_dir().join(RUNS_DIR);
        let root = runs.join(format!("{}-{started}", std::process::id()));
        fs::create_dir_all(&runs).expect("raiz das execuções de teste");
        let lock_path = root.with_extension(LOCK_EXTENSION);
        let lock = File::create_new(&lock_path).expect("trava da execução de teste");
        lock.lock().expect("a execução deveria travar a própria raiz");
        fs::create_dir(&root).expect("raiz da execução de teste");
        spawn_janitor(&lock_path);
        Run { root, lock }
    })
}

fn spawn_janitor(lock_path: &Path) {
    Command::new(std::env::current_exe().expect("binário de teste"))
        .args([JANITOR_TEST, "--exact", "--ignored"])
        .env(JANITOR_LOCK_ENV, lock_path)
        .current_dir(std::env::temp_dir())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("o processo de limpeza deveria iniciar");
}

fn remove_abandoned_runs(runs: &Path) {
    for entry in fs::read_dir(runs).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|extension| extension != LOCK_EXTENSION) {
            continue;
        }
        let Ok(lock) = File::open(&path) else { continue };
        match lock.try_lock() {
            Ok(()) => remove_run(&path, lock),
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(error)) => eprintln!("trava {}: {error}", path.display()),
        }
    }
}

// A trava só sai depois das pastas: se algo ainda as segura, a próxima execução tenta de novo.
fn remove_run(lock_path: &Path, mut lock: File) {
    let mut dirs = vec![lock_path.with_extension("")];
    let mut listed = String::new();
    if lock.rewind().and_then(|()| lock.read_to_string(&mut listed)).is_err() {
        return;
    }
    dirs.extend(listed.lines().map(PathBuf::from).filter(|dir| is_test_app_dir(dir)));
    let deadline = Instant::now() + REMOVAL_TIMEOUT;
    loop {
        dirs.retain(|dir| !removed(dir));
        if dirs.is_empty() {
            let _ = fs::remove_file(lock_path);
            return;
        }
        if Instant::now() >= deadline {
            return;
        }
        std::thread::sleep(RETRY_INTERVAL);
    }
}

fn removed(dir: &Path) -> bool {
    match fs::remove_dir_all(dir) {
        Ok(()) => true,
        Err(error) => error.kind() == ErrorKind::NotFound,
    }
}

// O ponto final exige o sufixo da execução: nem os dados reais nem o identificador base casam.
fn is_test_app_dir(dir: &Path) -> bool {
    let prefix = format!("{}.", crate::mcp::support::TEST_APP_IDENTIFIER);
    dir.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| name.starts_with(&prefix))
}

#[test]
#[ignore = "processo auxiliar iniciado por current_run"]
fn janitor() {
    let Some(lock_path) = std::env::var_os(JANITOR_LOCK_ENV).map(PathBuf::from) else {
        return;
    };
    let runs = lock_path.parent().expect("a trava fica na raiz das execuções");
    remove_abandoned_runs(runs);
    let Ok(lock) = File::open(&lock_path) else { return };
    lock.lock().expect("a trava deveria ser liberada no fim da execução");
    remove_run(&lock_path, lock);
}

#[test]
#[ignore = "processo auxiliar de execucao_abortada_com_banco_aberto_nao_deixa_pastas"]
fn aborted_run() {
    let Some(report) = std::env::var_os(ABORTED_RUN_ENV) else {
        return;
    };
    let data_dir = temp_dir().join("banco-aberto");
    let app = crate::mcp::support::build_app(&data_dir);
    let app_data = tauri::Manager::path(&app).app_data_dir().expect("pasta de dados do app");
    fs::create_dir_all(&app_data).expect("pasta de dados criada");
    assert!(data_dir.join("vokia.db").is_file());
    fs::write(report, format!("{}\n{}", temp_dir().display(), app_data.display())).expect("relatório");
    std::process::abort();
}

#[test]
fn execucao_abortada_com_banco_aberto_nao_deixa_pastas() {
    let report = temp_dir().join("execucao-abortada.txt");
    let status = Command::new(std::env::current_exe().expect("binário de teste"))
        .args([ABORTED_RUN_TEST, "--exact", "--ignored"])
        .env(ABORTED_RUN_ENV, &report)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("a execução filha deveria iniciar");
    assert!(!status.success(), "a execução filha deveria abortar");

    let created = fs::read_to_string(&report).expect("a execução filha deveria relatar as pastas");
    let dirs: Vec<PathBuf> = created.lines().map(PathBuf::from).collect();
    assert_eq!(dirs.len(), 2);
    let deadline = Instant::now() + REMOVAL_TIMEOUT;
    while dirs.iter().any(|dir| dir.exists()) && Instant::now() < deadline {
        std::thread::sleep(RETRY_INTERVAL);
    }
    for dir in dirs {
        assert!(!dir.exists(), "sobrou {}", dir.display());
    }
}

#[test]
fn limpeza_externa_so_aceita_pasta_de_app_de_teste() {
    let app_data = Path::new("dados");
    assert!(is_test_app_dir(&app_data.join("com.vokia.desktop.cargo-test.vokia-mcp-backlog-1-0")));
    for name in ["com.vokia.desktop", "com.vokia.desktop.dev", "com.vokia.desktop.cargo-test", ""] {
        assert!(!is_test_app_dir(&app_data.join(name)), "{name}");
    }
}
