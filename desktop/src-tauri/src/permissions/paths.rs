use std::path::Path;

const DISCARD_DEVICES: [&str; 6] = ["$null", "/dev/null", "/dev/stdout", "/dev/stderr", "/dev/tty", "nul"];
// Pastas pessoais e temporárias escritas por variável: não dá para resolver aqui, e nenhuma fica no projeto.
const OUTSIDE_VARIABLES: [&str; 13] = [
    "$home",
    "${home",
    "$env:",
    "${env:",
    "%userprofile%",
    "%appdata%",
    "%localappdata%",
    "%temp%",
    "%tmp%",
    "$userprofile",
    "$appdata",
    "$localappdata",
    "$tmpdir",
];

pub(super) fn normalize(path: &str) -> String {
    path.trim().replace('\\', "/").to_lowercase().trim_end_matches('/').to_string()
}

pub(super) fn normalized_root(path: &str) -> Option<String> {
    Some(normalize(path)).filter(|root| !root.is_empty())
}

pub(super) fn inside_any(path: &str, roots: &[String]) -> bool {
    roots.iter().any(|root| inside(path, root))
}

fn inside(path: &str, root: &str) -> bool {
    if path.split('/').any(|segment| segment == "..") {
        return false;
    }
    if !(path == root || path.starts_with(&format!("{root}/"))) {
        return false;
    }
    if let (Ok(canon_path), Ok(canon_root)) = (std::fs::canonicalize(Path::new(path)), std::fs::canonicalize(Path::new(root))) {
        return canon_path.starts_with(&canon_root);
    }
    true
}

// Caminho completo e sem `..`, partindo de `cwd` quando relativo. Subir além da raiz deixa o `..`, que `inside` recusa.
pub(super) fn resolve(path: &str, cwd: &str) -> String {
    let normalized = drive_of_git_bash(normalize(path));
    let full = if is_absolute(&normalized) { normalized } else { format!("{cwd}/{normalized}") };
    let mut parts: Vec<&str> = Vec::new();
    for part in full.split('/') {
        match part {
            "." => {}
            ".." if parts.last().is_some_and(|last| !last.is_empty() && *last != "..") => {
                parts.pop();
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

// `/c/projetos` é como o Git Bash escreve `c:/projetos`.
fn drive_of_git_bash(path: String) -> String {
    let bytes = path.as_bytes();
    let drive = cfg!(windows)
        && bytes.len() >= 2
        && bytes[0] == b'/'
        && bytes[1].is_ascii_alphabetic()
        && (bytes.len() == 2 || bytes[2] == b'/');
    if drive {
        format!("{}:{}", &path[1..2], &path[2..])
    } else {
        path
    }
}

fn is_absolute(path: &str) -> bool {
    path.starts_with('/') || path.starts_with('~') || has_drive(path)
}

fn has_drive(path: &str) -> bool {
    let bytes = path.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes.len() == 2 || matches!(bytes[2], b'/' | b'\\'))
}

pub(super) fn is_discard_device(word: &str) -> bool {
    DISCARD_DEVICES.contains(&word.to_lowercase().as_str())
}

pub(super) fn uses_outside_variable(word: &str) -> bool {
    let lower = word.to_lowercase();
    OUTSIDE_VARIABLES.iter().any(|variable| lower.contains(variable))
}

// Só o que pode sair do projeto: um caminho relativo sem `..` já está dentro dele.
pub(super) fn is_path_like(word: &str) -> bool {
    if word.contains("://") {
        return word.to_lowercase().starts_with("file:");
    }
    word.starts_with('~') || has_drive(word) || word.split(['/', '\\']).any(|segment| segment == "..") || from_disk_root(word)
}

// `/api/users` e `\d+` são rotas e expressões, não caminhos: a primeira pasta precisa existir no disco.
fn from_disk_root(word: &str) -> bool {
    if !word.starts_with(['/', '\\']) {
        return false;
    }
    if word.starts_with("\\\\") {
        return word[2..].starts_with(|c: char| c.is_ascii_alphanumeric()) && word[2..].contains('\\');
    }
    let normalized = drive_of_git_bash(word.replace('\\', "/"));
    if has_drive(&normalized) {
        // `/c` sozinho também é opção do cmd; quem apaga trata qualquer barra como caminho.
        return word.len() > 2;
    }
    let first = normalized[1..].split('/').next().unwrap_or_default();
    first.is_empty() || UNIX_ROOTS.contains(&first) || Path::new(&format!("/{first}")).exists()
}

const UNIX_ROOTS: [&str; 16] = [
    "etc", "usr", "home", "var", "root", "opt", "bin", "sbin", "lib", "tmp", "mnt", "proc", "sys", "dev", "boot", "Users",
];
