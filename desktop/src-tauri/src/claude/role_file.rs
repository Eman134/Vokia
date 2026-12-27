use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use tokio::process::Command;

// O Windows aceita 32.767 caracteres na linha inteira; a folga fica para as flags e as pastas do projeto.
pub(super) const ROLE_ARGUMENT_MAX_CHARS: usize = 16_000;
const ROLES_FOLDER: &str = "vokia-roles";
const ROLE_FILE_MAX_AGE: Duration = Duration::from_secs(24 * 60 * 60);

pub(super) fn append_role(command: &mut Command, role: &str) {
    if role.trim().is_empty() {
        return;
    }
    if role.encode_utf16().count() > ROLE_ARGUMENT_MAX_CHARS {
        match write_role(&std::env::temp_dir().join(ROLES_FOLDER), role) {
            Ok(path) => {
                command.arg("--append-system-prompt-file").arg(path);
                return;
            }
            Err(error) => crate::diagnostics::log_warn!("Papel do agente não gravado em arquivo, segue no argumento: {error}"),
        }
    }
    command.args(["--append-system-prompt", role]);
}

// Nome pelo conteúdo: sessões com o mesmo papel dividem o arquivo. Os antigos saem na próxima gravação.
fn write_role(dir: &Path, role: &str) -> io::Result<PathBuf> {
    std::fs::create_dir_all(dir)?;
    remove_expired(dir);
    let mut hasher = DefaultHasher::new();
    role.hash(&mut hasher);
    let path = dir.join(format!("{:016x}.md", hasher.finish()));
    std::fs::write(&path, role)?;
    Ok(path)
}

fn remove_expired(dir: &Path) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let expired = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .is_ok_and(|at| at.elapsed().is_ok_and(|age| age > ROLE_FILE_MAX_AGE));
        if expired {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
#[path = "../../tests/role_file_tests.rs"]
mod tests;
