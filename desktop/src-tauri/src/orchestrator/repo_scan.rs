use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use tauri::{AppHandle, Manager};

use crate::commands::learning::{emit_learning_changed, save_memory_graph_fact, MemoryGraphSaveArgs};
use crate::commands::workspace_tree::{symbol_overview_exec, OverviewFile};
use crate::db::DbState;
use crate::i18n::{self, locale_from_db, Locale};

const DEFAULT_MAX_ENTRIES: usize = 24;
const HARD_MAX_ENTRIES: usize = 200;
const MAX_SYMBOLS_PER_ENTRY: usize = 12;
const MAX_FILES_PER_ENTRY: usize = 8;
const ROOT_DIR_LABEL: &str = ".";
const MAP_CATEGORY: &str = "mapa-arquivos";
const MAP_WING: &str = "arquitetura";

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProjectGraphOutcome {
    pub status: String,
    pub project_id: i64,
    pub created_memories: usize,
    pub linked_files: usize,
    pub truncated: bool,
    pub scan_limit_reached: bool,
    pub summary: String,
}

struct DirGroup<'a> {
    dir: String,
    files: Vec<&'a OverviewFile>,
}

impl DirGroup<'_> {
    fn save_args(&self, project_id: i64, locale: Locale) -> MemoryGraphSaveArgs {
        let symbols: Vec<String> = self
            .files
            .iter()
            .flat_map(|file| &file.symbols)
            .take(MAX_SYMBOLS_PER_ENTRY)
            .map(|symbol| format!("{} ({})", symbol.name, symbol.kind))
            .collect();
        let fact = i18n::format(
            locale,
            "commands.workspaceTree.symbolMapFact",
            &[
                ("dir", &self.dir),
                ("files", &self.files.len().to_string()),
                ("symbols", &symbols.join(", ")),
            ],
        );
        MemoryGraphSaveArgs {
            project_id,
            fact,
            category: Some(MAP_CATEGORY.to_string()),
            files: self.files.iter().take(MAX_FILES_PER_ENTRY).map(|f| f.relative_path.clone()).collect(),
            card_id: None,
            author: None,
            wing: Some(MAP_WING.to_string()),
            room: Some(self.dir.clone()),
            supersede_id: None,
            keywords: vec![self.dir.clone()],
            relations: Vec::new(),
        }
    }
}

// Maiores diretórios primeiro; o desempate por nome mantém o corte reprodutível.
fn group_by_top_dir(files: &[OverviewFile]) -> Vec<DirGroup<'_>> {
    let mut by_dir: BTreeMap<&str, Vec<&OverviewFile>> = BTreeMap::new();
    for file in files {
        let dir = file.relative_path.split_once('/').map_or(ROOT_DIR_LABEL, |(top, _)| top);
        by_dir.entry(dir).or_default().push(file);
    }
    let mut groups: Vec<DirGroup> =
        by_dir.into_iter().map(|(dir, files)| DirGroup { dir: dir.to_string(), files }).collect();
    groups.sort_by(|a, b| b.files.len().cmp(&a.files.len()).then_with(|| a.dir.cmp(&b.dir)));
    groups
}

pub(crate) async fn scan_project_graph_for_project(
    app: &AppHandle,
    project_id: i64,
    max_files: Option<usize>,
    max_entries: Option<usize>,
) -> Result<ScanProjectGraphOutcome, String> {
    let overview = symbol_overview_exec(app, project_id, max_files).await?;
    let max_entries = max_entries.unwrap_or(DEFAULT_MAX_ENTRIES).clamp(1, HARD_MAX_ENTRIES);

    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let locale = locale_from_db(db);
    if overview.files.is_empty() {
        return Err(i18n::text(locale, "commands.workspaceTree.symbolMapEmpty").to_string());
    }
    let project = db.project(project_id).map_err(|e| e.to_string())?;

    let groups = group_by_top_dir(&overview.files);
    let truncated = groups.len() > max_entries;
    let mut created_memories = 0usize;
    let mut linked_files = BTreeSet::new();
    for group in groups.iter().take(max_entries) {
        let args = group.save_args(project_id, locale);
        let files = args.files.clone();
        if save_memory_graph_fact(db, args).is_ok() {
            created_memories += 1;
            linked_files.extend(files);
        }
    }
    emit_learning_changed(app, project_id);

    let capped_at = truncated.then_some(max_entries);
    let summary = summary_text(
        locale,
        &project.name,
        created_memories,
        linked_files.len(),
        capped_at,
        overview.scan_limit_reached,
    );
    Ok(ScanProjectGraphOutcome {
        status: "completed".to_string(),
        project_id,
        created_memories,
        linked_files: linked_files.len(),
        truncated,
        scan_limit_reached: overview.scan_limit_reached,
        summary,
    })
}

fn summary_text(
    locale: Locale,
    project_name: &str,
    memories: usize,
    files: usize,
    capped_at: Option<usize>,
    scan_limit_reached: bool,
) -> String {
    let mut summary = i18n::format(
        locale,
        "commands.workspaceTree.symbolMapSummary",
        &[("name", project_name), ("memories", &memories.to_string()), ("files", &files.to_string())],
    );
    if let Some(max) = capped_at {
        summary.push_str(&i18n::format(locale, "commands.workspaceTree.symbolMapEntryCap", &[("max", &max.to_string())]));
    }
    if scan_limit_reached {
        summary.push_str(i18n::text(locale, "commands.workspaceTree.symbolMapScanCap"));
    }
    summary
}
