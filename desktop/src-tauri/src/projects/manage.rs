use std::sync::atomic::{AtomicBool, Ordering};

use serde::Deserialize;

use crate::db::{Db, NewProject, Project, ORIGIN_FOLDER, ORIGIN_GITHUB};

use super::error::{ErrorCode, ProjectError};
use super::folder::inspect_folder;
use super::github::{create_from_github, GithubOrigin};

// Espelha as chaves de desktop/src/features/projects/projectIcons.ts.
const PROJECT_ICONS: [&str; 40] = [
    "folder",
    "circle",
    "target",
    "triangle",
    "square",
    "diamond",
    "document",
    "diagram",
    "whiteboard",
    "star",
    "heart",
    "bolt",
    "flag",
    "bookmark",
    "hexagon",
    "cross",
    "moon",
    "cloud",
    "leaf",
    "bars",
    "lock",
    "bell",
    "mountain",
    "sun",
    "code",
    "terminal",
    "gitBranch",
    "cpu",
    "database",
    "globe",
    "rocket",
    "layers",
    "shield",
    "package",
    "bug",
    "wrench",
    "sparkles",
    "compass",
    "key",
    "box",
];
// Espelha as chaves de desktop/src/features/projects/projectColors.ts.
const PROJECT_COLORS: [&str; 16] = [
    "rose", "peach", "yellow", "green", "teal", "blue", "purple", "pink",
    "indigo", "cyan", "emerald", "lime", "amber", "orange", "slate", "crimson",
];
const CUSTOM_IMAGE_MAX_BYTES: usize = 350_000;
const SETUP_COMMAND_MAX_CHARS: usize = 300;
static CREATE_RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Origin {
    Folder { path: String },
    Github(GithubOrigin),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewProjectInput {
    pub(super) name: String,
    pub(super) symbol: String,
    pub(super) description: String,
    color: Option<String>,
    origin: Origin,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectEdit {
    name: String,
    symbol: String,
    description: String,
    color: String,
    setup_command: Option<String>,
    #[serde(default)]
    teardown_command: Option<String>,
    #[serde(default)]
    worktree_copy_paths: Option<String>,
    #[serde(default)]
    worktree_cache_node: bool,
    #[serde(default)]
    worktree_cache_rust: bool,
    #[serde(default)]
    verification_commands: Option<String>,
    #[serde(default = "default_verification_max_attempts")]
    verification_max_attempts: i64,
}

fn default_verification_max_attempts() -> i64 {
    3
}

struct CreateGuard;

impl CreateGuard {
    fn acquire() -> Result<CreateGuard, ProjectError> {
        CREATE_RUNNING
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map(|_| CreateGuard)
            .map_err(|_| {
                ProjectError::new(
                    ErrorCode::CreateInProgress,
                    crate::i18n::text(crate::i18n::Locale::PtBr, "projects.creationInProgress"),
                )
            })
    }
}

impl Drop for CreateGuard {
    fn drop(&mut self) {
        CREATE_RUNNING.store(false, Ordering::SeqCst);
    }
}

fn is_valid_custom_image(symbol: &str) -> bool {
    if symbol.len() > CUSTOM_IMAGE_MAX_BYTES {
        return false;
    }
    const PREFIXES: [&str; 4] = [
        "data:image/png;base64,",
        "data:image/jpeg;base64,",
        "data:image/webp;base64,",
        "data:image/gif;base64,",
    ];
    PREFIXES.iter().any(|prefix| symbol.starts_with(prefix))
}

fn ensure_known_icon(symbol: &str) -> Result<(), ProjectError> {
    if PROJECT_ICONS.contains(&symbol) || is_valid_custom_image(symbol) {
        return Ok(());
    }
    Err(ProjectError::new(
        ErrorCode::InvalidIcon,
        crate::i18n::text(crate::i18n::Locale::PtBr, "projects.invalidIcon"),
    ))
}

fn is_valid_hex_color(color: &str) -> bool {
    color.len() == 7
        && color.starts_with('#')
        && color[1..].bytes().all(|b| b.is_ascii_hexdigit())
}

fn ensure_known_color(color: &str) -> Result<(), ProjectError> {
    if PROJECT_COLORS.contains(&color) || is_valid_hex_color(color) {
        return Ok(());
    }
    Err(ProjectError::new(
        ErrorCode::InvalidColor,
        crate::i18n::text(crate::i18n::Locale::PtBr, "projects.invalidColor"),
    ))
}

fn normalize_lifecycle_command(
    raw: Option<String>,
    label: &str,
) -> Result<Option<String>, ProjectError> {
    let Some(trimmed) = raw.as_deref().map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    if trimmed.chars().count() > SETUP_COMMAND_MAX_CHARS {
        return Err(ProjectError::new(
            ErrorCode::SetupCommandTooLong,
            format!("O comando de {label} passa de {SETUP_COMMAND_MAX_CHARS} caracteres."),
        ));
    }
    Ok(Some(trimmed.to_string()))
}

pub fn update_project(db: &Db, id: i64, edit: ProjectEdit) -> Result<Project, ProjectError> {
    let symbol = edit.symbol.trim();
    ensure_known_icon(symbol)?;
    ensure_known_color(&edit.color)?;
    let setup_command = normalize_lifecycle_command(edit.setup_command, "preparo")?;
    let teardown_command = normalize_lifecycle_command(edit.teardown_command, "encerramento")?;
    let worktree_copy_paths = edit
        .worktree_copy_paths
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string);
    let verification_commands = edit
        .verification_commands
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string);
    Ok(db.update_project(
        id,
        &edit.name,
        symbol,
        &edit.description,
        &edit.color,
        setup_command.as_deref(),
        teardown_command.as_deref(),
        worktree_copy_paths.as_deref(),
        edit.worktree_cache_node,
        edit.worktree_cache_rust,
        verification_commands.as_deref(),
        edit.verification_max_attempts,
    )?)
}

pub fn pin_project(db: &Db, id: Option<i64>) -> Result<(), ProjectError> {
    Ok(db.pin_project(id)?)
}

pub async fn create_project(db: &Db, input: NewProjectInput) -> Result<Project, ProjectError> {
    let _guard = CreateGuard::acquire()?;
    ensure_known_icon(input.symbol.trim())?;
    if let Some(color) = input.color.as_deref() {
        ensure_known_color(color)?;
    }
    let project = match &input.origin {
        Origin::Folder { path } => {
            let info = inspect_folder(path).await?;
            let project = NewProject {
                name: &input.name,
                symbol: &input.symbol,
                description: &input.description,
                path: &info.path,
                origin_kind: if info.github_repo.is_some() {
                    ORIGIN_GITHUB
                } else {
                    ORIGIN_FOLDER
                },
                origin_repo: info.github_repo.as_deref(),
            };
            db.insert_project(&project)?
        }
        Origin::Github(origin) => create_from_github(db, &input, origin).await?,
    };
    // insert_project grava o projeto sem cor, por isso a cor entra num segundo passo.
    match input.color.as_deref() {
        Some(color) => Ok(db.update_project(
            project.id,
            &project.name,
            &project.symbol,
            &project.description,
            color,
            None,
            None,
            None,
            false,
            false,
            None,
            3,
        )?),
        None => Ok(project),
    }
}

#[cfg(test)]
#[path = "../../tests/project_color_tests.rs"]
mod tests;
