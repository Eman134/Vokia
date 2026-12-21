use std::fs;
use std::path::{Path, PathBuf};

pub(super) const EXCLUDED_DIRS: [&str; 10] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".maestri",
    ".vokia",
    ".venv",
    "__pycache__",
    ".next",
];

pub(super) const MAX_FILE_BYTES: u64 = 512 * 1024;
pub(super) const DEFAULT_MAX_FILES: usize = 4_000;

pub(super) struct FileListing {
    pub files: Vec<PathBuf>,
    pub limit_reached: bool,
}

// Percurso determinístico (nomes ordenados), sem symlinks e sem as pastas de dependências/build.
pub(super) fn collect_files(root: &Path, max_files: usize) -> FileListing {
    let mut files = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(read_dir) = fs::read_dir(&dir) else {
            continue;
        };
        let mut entries: Vec<_> = read_dir.flatten().collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            if file_type.is_dir() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if !EXCLUDED_DIRS.contains(&name.as_str()) {
                    stack.push(entry.path());
                }
                continue;
            }
            if !file_type.is_file() {
                continue;
            }
            if files.len() >= max_files {
                return FileListing { files, limit_reached: true };
            }
            files.push(entry.path());
        }
    }
    FileListing { files, limit_reached: false }
}
