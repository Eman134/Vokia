use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex as StdMutex, OnceLock};
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::db::{DbState, Project, ORIGIN_GITHUB};
use crate::projects::{self, FolderTree};
use crate::providers::ProviderProtocol;

use super::error::FlowError;

const NO_FOLDER_MESSAGE: &str =
    "O projeto do pedido não tem uma pasta. Escolha a pasta do projeto para enviar pedidos.";
pub(super) const PROJECT_RULE: &str =
    "Você trabalha na pasta do projeto: use as ferramentas só dentro dela e nunca fora. Testes isolados (dados, arquivos ou estado que não podem tocar o projeto real): use um worktree ou, para arquivos e pastas temporários, a pasta `temp` que fica no mesmo nível da pasta `worktrees` (nos dados do app); nunca crie pastas temporárias dentro do projeto nem em outro diretório.";
const PROJECT_IDENTITY_PREFIX: &str = "Projeto em contexto: \"";
const PROJECT_IDENTITY_PATH_PREFIX: &str = "\", na pasta ";
const PROJECT_DESCRIPTION_PREFIX: &str = "Descrição do projeto: ";
const PROJECT_DESCRIPTION_LIMIT: usize = 500;
const PROJECT_REPO_PREFIX: &str = "Repositório do projeto no GitHub: ";
const PROJECT_NAME_RULE_PREFIX: &str = "O nome do projeto é só \"";
const PROJECT_NAME_RULE_SUFFIX: &str = "\": mesmo que a pasta, o repositório ou o programa que você roda tenham outro nome, não o use e não proponha renomear nada por causa disso. Quando o usuário falar do projeto, é esse.";
const TRUNCATION_MARK: &str = "…";
const PROJECT_TREE_HEADER_PREFIX: &str = "Estrutura da pasta do projeto, até ";
const PROJECT_TREE_HEADER_SUFFIX: &str = " níveis, um caminho relativo por linha e pastas terminadas em \"/\". É um retrato do momento em que a sessão abriu; pastas de dependência e de build ficam de fora; use as ferramentas se precisar do estado atual:";
const PROJECT_TREE_OMITTED_PREFIX: &str = "… e mais ";
const PROJECT_TREE_OMITTED_LOWER_BOUND_PREFIX: &str = "… e mais de ";
const PROJECT_TREE_OMITTED_SUFFIX: &str = " entradas não listadas.";
const PROJECT_TREE_EMPTY: &str = "A pasta do projeto está vazia.";
// Orçamento do bloco no prompt: bem menor que o da leitura da pasta, que segue com os limites de projects::folder_tree.
const PROMPT_TREE_MAX_DEPTH: usize = 2;
const PROMPT_TREE_MAX_ENTRIES: usize = 60;
const TREE_CACHE_TTL: Duration = Duration::from_secs(30);

static TREE_CACHE: OnceLock<StdMutex<HashMap<PathBuf, (Instant, FolderTree)>>> = OnceLock::new();

fn tree_cache() -> &'static StdMutex<HashMap<PathBuf, (Instant, FolderTree)>> {
    TREE_CACHE.get_or_init(Default::default)
}

fn cached_tree(dir: &Path) -> Option<FolderTree> {
    let cache = tree_cache().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    let (scanned_at, tree) = cache.get(dir)?;
    (scanned_at.elapsed() < TREE_CACHE_TTL).then(|| tree.clone())
}

fn store_tree(dir: PathBuf, tree: &FolderTree) {
    let mut cache = tree_cache().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.insert(dir, (Instant::now(), tree.clone()));
}
const PROMPT_TREE_MAX_CHARS: usize = 1800;
const ROOT_INSTRUCTION_FILES: &[&str] = &["CLAUDE.md", "AGENTS.md"];
pub(super) const ROOT_INSTRUCTIONS_LABEL: &str = "Instruções da raiz do projeto";
// Por arquivo: o texto vai em toda sessão nova, então um arquivo gigante não pode tomar o prompt.
pub(super) const ROOT_INSTRUCTIONS_MAX_CHARS: usize = 8000;
pub(super) const ROOT_INSTRUCTIONS_TRUNCATED: &str = "[incompleto: leia o arquivo para o resto]";
pub(super) const GLOBAL_INSTRUCTION_FILE_MAX_CHARS: usize = ROOT_INSTRUCTIONS_MAX_CHARS;
pub(super) const GLOBAL_INSTRUCTIONS_MAX_CHARS: usize = 16_000;
pub(super) const GLOBAL_INSTRUCTIONS_TRUNCATED: &str =
    "[incompleto: instruções globais truncadas pelo limite de contexto]";
const RESERVED_FOOTER_CHARS: usize = 64;

pub(super) fn load_project(app: &AppHandle, project_id: i64) -> Result<Project, FlowError> {
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| FlowError::ProjectFolder(error.to_string()))?;
    db.project(project_id)
        .map_err(|error| FlowError::ProjectFolder(error.to_string()))
}

// Projeto fixado e rótulos de todos os projetos: o Ember usa para identificar o projeto de um pedido.
pub(super) struct ProjectChoices {
    pub(super) pinned: Option<String>,
    pub(super) labels: Vec<String>,
}

// Nomes não são únicos: o rótulo leva o id, e a escolha volta por ele.
const PROJECT_LABEL_ID_PREFIX: &str = " (#";
const PROJECT_LABEL_ID_SUFFIX: &str = ")";

pub(super) fn project_label(name: &str, id: i64) -> String {
    format!("{name}{PROJECT_LABEL_ID_PREFIX}{id}{PROJECT_LABEL_ID_SUFFIX}")
}

fn project_id_of_label(answer: &str) -> Option<i64> {
    let (_, digits) = answer
        .strip_suffix(PROJECT_LABEL_ID_SUFFIX)?
        .rsplit_once(PROJECT_LABEL_ID_PREFIX)?;
    digits.parse().ok()
}

fn list_projects(app: &AppHandle) -> Result<Vec<Project>, FlowError> {
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| FlowError::ProjectFolder(error.to_string()))?;
    db.list_projects()
        .map_err(|error| FlowError::ProjectFolder(error.to_string()))
}

pub(super) fn project_choices(app: &AppHandle) -> Result<ProjectChoices, FlowError> {
    let projects = list_projects(app)?;
    Ok(ProjectChoices {
        pinned: projects
            .iter()
            .find(|project| project.pinned)
            .map(|project| project_label(&project.name, project.id)),
        labels: projects
            .iter()
            .map(|project| project_label(&project.name, project.id))
            .collect(),
    })
}

// Projeto escolhido numa decisão, pelo id do rótulo; None quando o texto não é o rótulo de um projeto existente.
pub(super) fn project_id_from_choice(
    app: &AppHandle,
    answer: &str,
) -> Result<Option<i64>, FlowError> {
    let Some(id) = project_id_of_label(answer) else {
        return Ok(None);
    };
    Ok(list_projects(app)?
        .into_iter()
        .find(|project| project.id == id && project_label(&project.name, project.id) == answer)
        .map(|project| project.id))
}

pub(super) fn project_dir(app: &AppHandle, project_id: i64) -> Result<PathBuf, FlowError> {
    project_dir_of(&load_project(app, project_id)?)
}

pub(super) fn project_dir_of(project: &Project) -> Result<PathBuf, FlowError> {
    if project.path.trim().is_empty() {
        return Err(FlowError::ProjectFolder(NO_FOLDER_MESSAGE.to_string()));
    }
    projects::ensure_directory(&project.path)
        .map_err(|error| FlowError::ProjectFolder(error.message().to_string()))
}

pub(super) async fn scan_structure(dir: &Path) -> Option<FolderTree> {
    if let Some(tree) = cached_tree(dir) {
        return Some(tree);
    }
    let owned = dir.to_path_buf();
    let scanned = tauri::async_runtime::spawn_blocking(move || projects::folder_tree(&owned)).await;
    let error = match scanned {
        Ok(Ok(tree)) => {
            store_tree(dir.to_path_buf(), &tree);
            return Some(tree);
        }
        Ok(Err(error)) => error.to_string(),
        Err(error) => error.to_string(),
    };
    eprintln!(
        "Não foi possível ler a estrutura da pasta do projeto {}: {error}",
        dir.display()
    );
    None
}

pub(super) fn project_context(project: &Project, tree: Option<&FolderTree>) -> String {
    let mut context = project_identity(project);
    for (file, text) in root_instructions(Path::new(&project.path)) {
        context.push_str(&format!("\n{ROOT_INSTRUCTIONS_LABEL} ({file}):\n{text}"));
    }
    if let Some(tree) = tree {
        context.push('\n');
        context.push_str(&project_tree_block(tree));
    }
    context
}

// O Ember só roteia pedidos: nem a árvore de arquivos nem as instruções da raiz entram no prompt dele.
pub(super) fn project_context_without_tree(project: &Project) -> String {
    project_identity(project)
}

// O Claude roda sem setting sources: sem isto, cada sessão nova gastaria uma ida à API lendo esses arquivos.
fn root_instructions(dir: &Path) -> Vec<(&'static str, String)> {
    ROOT_INSTRUCTION_FILES
        .iter()
        .filter_map(|file| {
            let path = dir.join(file);
            let text = match std::fs::read_to_string(&path) {
                Ok(text) => text,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
                Err(error) => {
                    eprintln!("Não foi possível ler {}: {error}", path.display());
                    return None;
                }
            };
            let text = text.trim();
            if text.is_empty() {
                return None;
            }
            Some((*file, capped_instructions(text)))
        })
        .collect()
}

fn capped_instructions(text: &str) -> String {
    capped_instructions_with_limit(text, ROOT_INSTRUCTIONS_MAX_CHARS, ROOT_INSTRUCTIONS_TRUNCATED)
}

fn capped_instructions_with_limit(text: &str, max_chars: usize, marker: &str) -> String {
    match text.char_indices().nth(max_chars) {
        Some((cut, _)) => format!("{}\n{marker}", &text[..cut]),
        None => text.to_string(),
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct GlobalInstructionsEnv {
    pub(super) claude_config_dir: Option<PathBuf>,
    pub(super) codex_home: Option<PathBuf>,
    pub(super) xdg_config_home: Option<PathBuf>,
}

impl GlobalInstructionsEnv {
    pub(super) fn from_process() -> Self {
        Self {
            claude_config_dir: non_empty_env_path("CLAUDE_CONFIG_DIR"),
            codex_home: non_empty_env_path("CODEX_HOME"),
            xdg_config_home: non_empty_env_path("XDG_CONFIG_HOME"),
        }
    }
}

fn non_empty_env_path(key: &str) -> Option<PathBuf> {
    let value = std::env::var_os(key)?;
    let text = value.to_string_lossy();
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    Some(PathBuf::from(trimmed))
}

pub(super) fn global_instructions(
    home_dir: Option<&Path>,
    protocol: ProviderProtocol,
    provider_id: &str,
) -> Option<String> {
    global_instructions_for_provider(
        home_dir,
        &GlobalInstructionsEnv::from_process(),
        protocol,
        provider_id,
    )
}

pub(super) fn global_instructions_for_provider(
    home_dir: Option<&Path>,
    env: &GlobalInstructionsEnv,
    protocol: ProviderProtocol,
    provider_id: &str,
) -> Option<String> {
    let mut candidates = collect_claude_global_paths(home_dir, env);
    candidates.extend(collect_provider_global_paths(
        home_dir,
        env,
        protocol,
        provider_id,
    ));

    let mut seen_paths = HashSet::new();
    let mut seen_contents = HashSet::new();
    let mut sections = Vec::new();

    for path in candidates {
        let canonical = std::fs::canonicalize(&path).unwrap_or_else(|_| path.clone());
        if !seen_paths.insert(canonical) {
            continue;
        }
        let raw = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(err) => {
                eprintln!("Não foi possível ler {}: {err}", path.display());
                continue;
            }
        };
        let trimmed = raw.trim();
        if trimmed.is_empty() || !seen_contents.insert(trimmed.to_string()) {
            continue;
        }
        let capped = capped_instructions_with_limit(
            trimmed,
            GLOBAL_INSTRUCTION_FILE_MAX_CHARS,
            ROOT_INSTRUCTIONS_TRUNCATED,
        );
        let origin = display_global_origin(&path, home_dir);
        sections.push(format!("[{origin}]\n{capped}"));
    }

    if sections.is_empty() {
        return None;
    }
    let combined = sections.join("\n\n");
    Some(capped_instructions_with_limit(
        &combined,
        GLOBAL_INSTRUCTIONS_MAX_CHARS,
        GLOBAL_INSTRUCTIONS_TRUNCATED,
    ))
}

fn collect_claude_global_paths(
    home_dir: Option<&Path>,
    env: &GlobalInstructionsEnv,
) -> Vec<PathBuf> {
    let Some(claude_dir) = env
        .claude_config_dir
        .clone()
        .or_else(|| home_dir.map(|home| home.join(".claude")))
    else {
        return Vec::new();
    };
    let mut paths = vec![claude_dir.join("CLAUDE.md")];
    let rules_dir = claude_dir.join("rules");
    let Ok(entries) = std::fs::read_dir(&rules_dir) else {
        return paths;
    };
    let mut rule_files: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
        })
        .collect();
    rule_files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    paths.extend(rule_files);
    paths
}

fn collect_provider_global_paths(
    home_dir: Option<&Path>,
    env: &GlobalInstructionsEnv,
    protocol: ProviderProtocol,
    provider_id: &str,
) -> Vec<PathBuf> {
    let id = provider_id.trim().to_ascii_lowercase();
    if matches!(
        protocol,
        ProviderProtocol::CodexAppServer | ProviderProtocol::CodexJsonl
    ) || id == "codex"
    {
        return env
            .codex_home
            .clone()
            .or_else(|| home_dir.map(|home| home.join(".codex")))
            .map(|dir| vec![dir.join("AGENTS.md")])
            .unwrap_or_default();
    }
    if protocol == ProviderProtocol::OpenCodeJson || id == "opencode" {
        return env
            .xdg_config_home
            .clone()
            .or_else(|| home_dir.map(|home| home.join(".config")))
            .map(|dir| vec![dir.join("opencode").join("AGENTS.md")])
            .unwrap_or_default();
    }
    if protocol == ProviderProtocol::AntigravityStream
        || matches!(id.as_str(), "antigravity" | "gemini-cli" | "gemini")
    {
        return home_dir
            .map(|home| vec![home.join(".gemini").join("GEMINI.md")])
            .unwrap_or_default();
    }
    Vec::new()
}

fn display_global_origin(path: &Path, home_dir: Option<&Path>) -> String {
    if let Some(home) = home_dir {
        if let Ok(rel) = path.strip_prefix(home) {
            let normalized = rel.to_string_lossy().replace('\\', "/");
            return format!("~/{normalized}");
        }
    }
    path.display().to_string()
}

fn project_identity(project: &Project) -> String {
    let name = project.name.trim();
    let mut sentences = vec![format!(
        "{PROJECT_IDENTITY_PREFIX}{name}{PROJECT_IDENTITY_PATH_PREFIX}{}.",
        project.path
    )];
    if let Some(description) = project_description(project) {
        sentences.push(format!("{PROJECT_DESCRIPTION_PREFIX}{description}"));
    }
    if project.origin_kind == ORIGIN_GITHUB {
        if let Some(repo) = project
            .origin_repo
            .as_deref()
            .map(str::trim)
            .filter(|repo| !repo.is_empty())
        {
            sentences.push(format!("{PROJECT_REPO_PREFIX}{repo}."));
        }
    }
    sentences.push(format!(
        "{PROJECT_NAME_RULE_PREFIX}{name}{PROJECT_NAME_RULE_SUFFIX}"
    ));
    sentences.join(" ")
}

fn entry_depth(entry: &str) -> usize {
    let trimmed = entry.trim_end_matches('/');
    if trimmed.is_empty() {
        return 0;
    }
    trimmed.chars().filter(|&c| c == '/').count() + 1
}

fn project_tree_block(tree: &FolderTree) -> String {
    if tree.entries.is_empty() && tree.omitted == 0 {
        return PROJECT_TREE_EMPTY.to_string();
    }
    let header = format!(
        "{PROJECT_TREE_HEADER_PREFIX}{PROMPT_TREE_MAX_DEPTH}{PROJECT_TREE_HEADER_SUFFIX}"
    );
    let mut lines = vec![header];
    let mut kept = 0usize;
    let mut used_chars = lines[0].chars().count();
    let mut cut_by_budget = 0usize;
    for entry in &tree.entries {
        let line_chars = entry.chars().count() + 1;
        if entry_depth(entry) > PROMPT_TREE_MAX_DEPTH
            || kept >= PROMPT_TREE_MAX_ENTRIES
            || used_chars + line_chars + RESERVED_FOOTER_CHARS > PROMPT_TREE_MAX_CHARS
        {
            cut_by_budget += 1;
            continue;
        }
        kept += 1;
        used_chars += line_chars;
        lines.push(entry.clone());
    }
    let omitted = tree.omitted + cut_by_budget;
    if omitted > 0 {
        let prefix = if tree.omitted_is_lower_bound {
            PROJECT_TREE_OMITTED_LOWER_BOUND_PREFIX
        } else {
            PROJECT_TREE_OMITTED_PREFIX
        };
        lines.push(format!("{prefix}{omitted}{PROJECT_TREE_OMITTED_SUFFIX}"));
    }
    lines.join("\n")
}

fn project_description(project: &Project) -> Option<String> {
    let description = project
        .description
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if description.is_empty() {
        return None;
    }
    if description.chars().count() <= PROJECT_DESCRIPTION_LIMIT {
        return Some(description);
    }
    let truncated: String = description
        .chars()
        .take(PROJECT_DESCRIPTION_LIMIT)
        .collect();
    Some(format!("{truncated}{TRUNCATION_MARK}"))
}

#[cfg(test)]
#[path = "project_context_tests.rs"]
mod tests;
