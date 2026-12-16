use std::fs;
use std::path::{Component, Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{self, locale_from_app, Locale};
use crate::projects::worktree;

use super::git_repo::GitRepo;

// Raiz já autorizada para o projeto; todo caminho recebido do cliente passa por aqui antes de tocar o disco.
pub(super) struct WorkspaceRoot {
    pub(super) path: PathBuf,
    pub(super) locale: Locale,
}

impl WorkspaceRoot {
    pub(super) fn authorize(app: &AppHandle, project_id: i64, requested_root: Option<&str>) -> Result<Self, String> {
        Ok(Self { path: authorized_root_path(app, project_id, requested_root)?, locale: locale_from_app(app) })
    }

    pub(super) fn join(&self, relative: Option<&str>) -> Result<PathBuf, String> {
        let clean = relative.unwrap_or("").trim();
        if clean.is_empty() {
            return Ok(self.path.clone());
        }
        let rel_path = Path::new(clean);
        if rel_path.is_absolute() {
            return Err(i18n::text(self.locale, "commandsExt.workspaceTree.invalidRelativePath").to_string());
        }
        let mut joined = self.path.clone();
        for component in rel_path.components() {
            match component {
                Component::Normal(part) => joined.push(part),
                Component::CurDir => {}
                Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                    return Err(self.outside_root());
                }
            }
        }
        Ok(joined)
    }

    pub(super) fn existing(&self, target: &Path) -> Result<PathBuf, String> {
        let canonical = fs::canonicalize(target).map_err(|error| error.to_string())?;
        if !canonical.starts_with(&self.path) {
            return Err(self.outside_root());
        }
        Ok(canonical)
    }

    pub(super) fn relative_of(&self, target: &Path) -> Result<String, String> {
        let rel = target.strip_prefix(&self.path).map_err(|_| self.outside_root())?;
        Ok(rel
            .components()
            .filter_map(|component| match component {
                Component::Normal(part) => Some(part.to_string_lossy().into_owned()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("/"))
    }

    pub(super) fn git(&self) -> Option<GitRepo> {
        GitRepo::locate(&self.path, self.locale)
    }

    pub(super) fn require_git(&self) -> Result<GitRepo, String> {
        self.git().ok_or_else(|| i18n::text(self.locale, "commands.workspaceTree.gitNotFound").to_string())
    }

    fn outside_root(&self) -> String {
        i18n::text(self.locale, "commands.workspaceTree.outsideRoot").to_string()
    }
}

pub(super) fn clean_display_path(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}


fn authorized_root_path(
    app: &AppHandle,
    project_id: i64,
    requested_root: Option<&str>,
) -> Result<PathBuf, String> {
    let locale = locale_from_app(app);
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|error| error.to_string())?;
    let project = db
        .project(project_id)
        .map_err(|error| error.to_string())?;
    let project_path = project.path.trim();
    if project_path.is_empty() {
        return Err(i18n::text(locale, "commands.workspaceTree.noLocalFolder").to_string());
    }
    let canonical_project = fs::canonicalize(project_path).map_err(|error| error.to_string())?;
    let Some(raw_root) = requested_root.map(str::trim).filter(|value| !value.is_empty()) else {
        return Ok(canonical_project);
    };
    let canonical_requested = fs::canonicalize(raw_root).map_err(|error| error.to_string())?;
    if canonical_requested == canonical_project {
        return Ok(canonical_requested);
    }
    if let Ok(data_dir) = app.path().app_data_dir() {
        let worktrees_dir = worktree::project_worktrees_dir(&data_dir, project_id);
        if let Ok(canonical_worktrees) = fs::canonicalize(&worktrees_dir) {
            if canonical_requested.starts_with(&canonical_worktrees) {
                return Ok(canonical_requested);
            }
        }
    }
    if let Ok(snapshot) = db.list_backlog(project_id) {
        let allowed_worktree = snapshot.items.into_iter().any(|item| {
            item.worktree_path
                .as_deref()
                .and_then(|path| fs::canonicalize(path).ok())
                .is_some_and(|path| path == canonical_requested)
        });
        if allowed_worktree {
            return Ok(canonical_requested);
        }
    }
    Err(i18n::text(locale, "commands.workspaceTree.folderOutsideProject").to_string())
}
