// App aberto pelo menu do desktop não lê o perfil do shell, onde os gerenciadores de Node entram no PATH.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub(super) fn version_manager_dirs(home: &Path, env: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let root = |name: &str, fallback: &str| env(name).map(PathBuf::from).unwrap_or_else(|| home.join(fallback));
    let mut dirs = Vec::new();

    dirs.extend(node_versions(&root("NVM_DIR", ".nvm").join("versions").join("node"), "bin"));
    let mut fnm_roots = vec![root("FNM_DIR", ".local/share/fnm")];
    fnm_roots.push(home.join(".fnm"));
    for fnm in fnm_roots {
        dirs.push(fnm.join("aliases").join("default").join("bin"));
        dirs.extend(node_versions(&fnm.join("node-versions"), "installation/bin"));
    }
    dirs.push(root("VOLTA_HOME", ".volta").join("bin"));
    let asdf = root("ASDF_DATA_DIR", ".asdf");
    dirs.push(asdf.join("shims"));
    dirs.push(asdf.join("bin"));
    dirs
}

// Da versão mais nova para a mais antiga.
fn node_versions(root: &Path, bin: &str) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut versions: Vec<_> = entries.flatten().map(|entry| entry.path()).collect();
    versions.sort_by_cached_key(|path| std::cmp::Reverse(version_of(path)));
    versions.into_iter().map(|version| version.join(bin)).collect()
}

fn version_of(path: &Path) -> Vec<u64> {
    let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
    name.trim_start_matches('v').split('.').map(|part| part.parse().unwrap_or(0)).collect()
}

#[cfg(test)]
#[path = "../../tests/version_managers_tests.rs"]
mod tests;
