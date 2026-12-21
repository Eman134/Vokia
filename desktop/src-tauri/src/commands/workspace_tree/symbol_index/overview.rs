use tauri::AppHandle;

use super::super::access::WorkspaceRoot;
use super::super::walk::DEFAULT_MAX_FILES;
use super::query::HARD_MAX_FILES;
use super::store::with_refreshed_index;

pub(crate) struct OverviewSymbol {
    pub name: String,
    pub kind: &'static str,
}

pub(crate) struct OverviewFile {
    pub relative_path: String,
    pub symbols: Vec<OverviewSymbol>,
}

pub(crate) struct SymbolOverview {
    pub files: Vec<OverviewFile>,
    pub scan_limit_reached: bool,
}

// Arquivos com ao menos um símbolo, em ordem de caminho e de linha.
pub(crate) async fn symbol_overview_exec(
    app: &AppHandle,
    project_id: i64,
    max_files: Option<usize>,
) -> Result<SymbolOverview, String> {
    let root = WorkspaceRoot::authorize(app, project_id, None)?;
    let max_files = max_files.unwrap_or(DEFAULT_MAX_FILES).clamp(1, HARD_MAX_FILES);

    tokio::task::spawn_blocking(move || {
        with_refreshed_index(&root, max_files, |index, report| SymbolOverview {
            files: index
                .files
                .iter()
                .filter(|(_, file)| !file.symbols.symbols.is_empty())
                .map(|(relative_path, file)| OverviewFile {
                    relative_path: relative_path.clone(),
                    symbols: file
                        .symbols
                        .symbols
                        .iter()
                        .map(|def| OverviewSymbol { name: def.name.clone(), kind: def.kind })
                        .collect(),
                })
                .collect(),
            scan_limit_reached: report.scan_limit_reached,
        })
    })
    .await
    .map_err(|err| err.to_string())
}
