use std::collections::HashMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::AppHandle;

use super::super::access::WorkspaceRoot;
use super::super::search::build_snippet;
use super::super::walk::DEFAULT_MAX_FILES;
use super::store::{with_refreshed_index, RootIndex};

const DEFAULT_MAX_RESULTS: usize = 30;
const HARD_MAX_RESULTS: usize = 100;
pub(super) const HARD_MAX_FILES: usize = 20_000;
const CALLERS_MATCH_MODE: &str = "textual";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FindSymbolArgs {
    pub project_id: i64,
    #[serde(default)]
    pub root_path: Option<String>,
    pub symbol: String,
    #[serde(default)]
    pub max_results: Option<usize>,
    #[serde(default)]
    pub max_files: Option<usize>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SymbolLocation {
    pub relative_path: String,
    pub line_number: u32,
    pub kind: Option<&'static str>,
    pub snippet: Option<String>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FindSymbolOutcome {
    pub symbol: String,
    pub definitions: Vec<SymbolLocation>,
    pub callers: Vec<SymbolLocation>,
    pub callers_match: &'static str,
    pub truncated: bool,
    pub scan_limit_reached: bool,
    pub skipped_files: usize,
    pub indexed_files: usize,
    pub reindexed_files: usize,
}

struct Hit {
    relative_path: String,
    line: u32,
    kind: Option<&'static str>,
}

pub(crate) async fn find_symbol_exec(app: &AppHandle, args: FindSymbolArgs) -> Result<FindSymbolOutcome, String> {
    let symbol = args.symbol.trim().to_string();
    if symbol.is_empty() {
        return Ok(FindSymbolOutcome { callers_match: CALLERS_MATCH_MODE, ..Default::default() });
    }
    let root = WorkspaceRoot::authorize(app, args.project_id, args.root_path.as_deref())?;
    let max_results = args.max_results.unwrap_or(DEFAULT_MAX_RESULTS).clamp(1, HARD_MAX_RESULTS);
    let max_files = args.max_files.unwrap_or(DEFAULT_MAX_FILES).clamp(1, HARD_MAX_FILES);

    tokio::task::spawn_blocking(move || find_symbol(&root, symbol, max_results, max_files))
        .await
        .map_err(|err| err.to_string())
}

fn find_symbol(root: &WorkspaceRoot, symbol: String, max_results: usize, max_files: usize) -> FindSymbolOutcome {
    let (mut definitions, mut callers, report, indexed_files) = with_refreshed_index(root, max_files, |index, report| {
        let (definitions, callers) = collect_hits(index, &symbol);
        (definitions, callers, report, index.files.len())
    });
    let truncated = definitions.len() > max_results || callers.len() > max_results;
    definitions.truncate(max_results);
    callers.truncate(max_results);

    FindSymbolOutcome {
        symbol,
        definitions: with_snippets(&root.path, definitions),
        callers: with_snippets(&root.path, callers),
        callers_match: CALLERS_MATCH_MODE,
        truncated,
        scan_limit_reached: report.scan_limit_reached,
        skipped_files: report.skipped_files,
        indexed_files,
        reindexed_files: report.reindexed_files,
    }
}

// O índice itera por caminho e as linhas já vêm crescentes, então a ordem de saída é estável.
fn collect_hits(index: &RootIndex, symbol: &str) -> (Vec<Hit>, Vec<Hit>) {
    let mut definitions = Vec::new();
    let mut callers = Vec::new();
    for (relative_path, file) in &index.files {
        let defs: Vec<_> = file.symbols.symbols.iter().filter(|def| def.name == symbol).collect();
        for def in &defs {
            definitions.push(Hit { relative_path: relative_path.clone(), line: def.line, kind: Some(def.kind) });
        }
        let defined_lines: Vec<u32> = defs.iter().map(|def| def.line).collect();
        for &line in file.symbols.refs.get(symbol).into_iter().flatten() {
            if !defined_lines.contains(&line) {
                callers.push(Hit { relative_path: relative_path.clone(), line, kind: None });
            }
        }
    }
    (definitions, callers)
}

fn with_snippets(root: &Path, hits: Vec<Hit>) -> Vec<SymbolLocation> {
    let mut sources: HashMap<String, Vec<String>> = HashMap::new();
    hits.into_iter()
        .map(|hit| {
            let lines = sources.entry(hit.relative_path.clone()).or_insert_with(|| {
                fs::read_to_string(root.join(&hit.relative_path))
                    .map(|text| text.lines().map(str::to_string).collect())
                    .unwrap_or_default()
            });
            let snippet = lines.get(hit.line as usize - 1).map(|line| build_snippet(line));
            SymbolLocation { relative_path: hit.relative_path, line_number: hit.line, kind: hit.kind, snippet }
        })
        .collect()
}
