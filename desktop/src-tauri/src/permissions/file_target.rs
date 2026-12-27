use std::path::Path;

use tauri::AppHandle;

use super::paths::{inside_any, normalized_root, resolve};
use super::roots::{project_root, worktrees_root};

// Caminho citado por um comando: relativo parte da pasta do projeto. Fora dela e dos worktrees, o usuário decide.
pub(crate) fn is_outside_project(app: &AppHandle, project_id: i64, path: &str) -> bool {
    let project = project_root(app, project_id);
    let roots: Vec<String> = project.iter().cloned().chain(worktrees_root(app, project_id)).collect();
    !is_inside(path, project.as_deref().unwrap_or_default(), &roots)
}

fn is_inside(path: &str, base: &str, roots: &[String]) -> bool {
    let normalized: Vec<String> = roots.iter().filter_map(|root| normalized_root(root)).collect();
    let located = resolve(path, &normalized_root(base).unwrap_or_default());
    inside_any(&located, &normalized) && !leaves_through_link(&Path::new(base).join(path), roots)
}

// O arquivo de destino ainda não existe: um link numa das pastas acima dele levaria a gravação para fora.
fn leaves_through_link(target: &Path, roots: &[String]) -> bool {
    let Some(real) = target.ancestors().find_map(|ancestor| std::fs::canonicalize(ancestor).ok()) else {
        return false;
    };
    let existing: Vec<_> = roots.iter().filter_map(|root| std::fs::canonicalize(root).ok()).collect();
    !existing.is_empty() && !existing.iter().any(|root| real.starts_with(root) || root.starts_with(&real))
}

#[cfg(test)]
#[path = "../../tests/file_target_tests.rs"]
mod tests;
