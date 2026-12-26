use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::SystemTime;

use super::super::access::WorkspaceRoot;
use super::super::walk::{collect_files, MAX_FILE_BYTES};
use super::extract::{index_text, FileSymbols, Language};

const BINARY_SAMPLE_BYTES: usize = 1024;

pub(super) struct IndexedFile {
    modified: Option<SystemTime>,
    len: u64,
    pub symbols: FileSymbols,
}

#[derive(Default)]
pub(super) struct RootIndex {
    pub files: BTreeMap<String, IndexedFile>,
}

#[derive(Default)]
pub(super) struct RefreshReport {
    pub reindexed_files: usize,
    pub skipped_files: usize,
    pub scan_limit_reached: bool,
}

// Cache por raiz mantido enquanto o app vive; cada consulta só relê arquivos cujo mtime ou tamanho mudou.
static INDEXES: OnceLock<Mutex<HashMap<PathBuf, RootIndex>>> = OnceLock::new();

pub(super) fn with_refreshed_index<T>(
    root: &WorkspaceRoot,
    max_files: usize,
    read: impl FnOnce(&RootIndex, RefreshReport) -> T,
) -> T {
    let registry = INDEXES.get_or_init(Mutex::default);
    let mut guard = registry.lock().unwrap_or_else(PoisonError::into_inner);
    let index = guard.entry(root.path.clone()).or_default();
    let report = index.refresh(root, max_files);
    read(index, report)
}

impl RootIndex {
    fn refresh(&mut self, root: &WorkspaceRoot, max_files: usize) -> RefreshReport {
        let listing = collect_files(&root.path, max_files);
        let mut report = RefreshReport { scan_limit_reached: listing.limit_reached, ..Default::default() };
        let mut seen = HashSet::new();

        for path in listing.files {
            let Some(language) = Language::from_path(&path) else {
                continue;
            };
            let Ok(relative) = root.relative_of(&path) else {
                continue;
            };
            seen.insert(relative.clone());
            let Ok(meta) = fs::metadata(&path) else {
                report.skipped_files += 1;
                self.files.remove(&relative);
                continue;
            };
            let modified = meta.modified().ok();
            if self.files.get(&relative).is_some_and(|f| f.modified == modified && f.len == meta.len()) {
                continue;
            }
            match read_symbols(&path, language, meta.len()) {
                Some(symbols) => {
                    self.files.insert(relative, IndexedFile { modified, len: meta.len(), symbols });
                    report.reindexed_files += 1;
                }
                None => {
                    self.files.remove(&relative);
                    report.skipped_files += 1;
                }
            }
        }
        self.files.retain(|relative, _| seen.contains(relative));
        report
    }
}

// Arquivos grandes ou binários nunca entram no cache, então são recontados como não lidos a cada consulta.
fn read_symbols(path: &Path, language: Language, len: u64) -> Option<FileSymbols> {
    if len > MAX_FILE_BYTES {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    let sample = bytes.len().min(BINARY_SAMPLE_BYTES);
    if bytes[..sample].contains(&0) {
        return None;
    }
    let text = std::str::from_utf8(&bytes).ok()?;
    Some(index_text(language, text))
}
