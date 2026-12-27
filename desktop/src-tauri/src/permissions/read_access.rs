// O que só lê passa no modo auto em qualquer pasta; a exceção são os lugares onde ficam senhas e chaves.
use super::planning::READ_ONLY_GIT_VERBS;
use super::tool_risk::{git_invocation, Program};

const READ_TOOLS: [&str; 17] = [
    "read", "glob", "grep", "ls", "list", "search", "view", "notebookread", "read_file", "view_file", "list_dir",
    "list_directory", "grep_search", "find_by_name", "codebase_search", "websearch", "webfetch",
];
const READ_PROGRAMS: [&str; 57] = [
    "ls", "dir", "cat", "type", "head", "tail", "wc", "grep", "egrep", "fgrep", "pwd", "echo", "printf", "stat", "tr", "nl", "cut",
    "diff", "cmp", "comm", "which", "where", "file", "du", "df", "basename", "dirname", "realpath", "readlink", "jq", "less", "more",
    "column", "test", "[", "[[", "true", "false", "sha256sum", "md5sum", "get-childitem", "gci", "get-content", "gc", "select-string",
    "sls", "get-location", "test-path", "resolve-path", "get-item", "select-object", "sort-object", "measure-object", "format-table",
    "format-list", "out-string", "get-filehash",
];
const FIND_WRITES: [&str; 8] = ["-delete", "-exec", "-execdir", "-ok", "-okdir", "-fprint", "-fprintf", "-fls"];
const AWK_EFFECTS: [&str; 4] = ["system", ">", "|", "getline"];
const SECRET_FOLDERS: [&str; 12] = [
    ".ssh", ".aws", ".gnupg", ".kube", ".azure", ".docker", ".password-store", "gcloud", "keychains", "credentials", "protect", "vault",
];
const SECRET_FILES: [&str; 15] = [
    ".netrc", "_netrc", ".npmrc", ".pypirc", ".pgpass", ".git-credentials", "credentials.json", ".credentials.json", "auth.json",
    "oauth_creds.json", "cookies", "login data", "shadow", "environ", "logins.json",
];
const SECRET_PREFIXES: [&str; 5] = [".env", "id_rsa", "id_ed25519", "id_ecdsa", "id_dsa"];
const SECRET_SUFFIXES: [&str; 7] = [".pem", ".key", ".pfx", ".p12", ".kdbx", ".keystore", ".ppk"];
const GLOB_CHARS: [char; 4] = ['*', '?', '[', '{'];

pub(super) fn is_read_tool(tool: &str) -> bool {
    READ_TOOLS.contains(&tool.trim().to_ascii_lowercase().as_str())
}

pub(super) fn only_reads(program: &Program) -> bool {
    let has_option = |short: char, long: &str| {
        program.args.iter().any(|arg| {
            let is_short = arg.starts_with('-') && !arg.starts_with("--");
            (is_short && arg.contains(short)) || arg.starts_with(long)
        })
    };
    match program.name.as_str() {
        "find" => !program.args.iter().any(|arg| FIND_WRITES.contains(&arg.as_str())),
        "fd" => !has_option('x', "--exec") && !has_option('X', "--exec"),
        "rg" => !program.args.iter().any(|arg| arg.starts_with("--pre") || arg.starts_with("--hostname-bin")),
        "sort" => !has_option('o', "--output") && !has_option('\0', "--compress-program"),
        "tree" => !has_option('o', "--output"),
        // O segundo arquivo do uniq é onde ele grava.
        "uniq" => program.args.iter().filter(|arg| !arg.starts_with('-')).count() <= 1,
        "sed" => prints_lines(program.args),
        "awk" => !has_option('i', "--include") && !program.args.iter().any(|arg| AWK_EFFECTS.iter().any(|effect| arg.contains(effect))),
        "git" => git_only_reads(program),
        name => READ_PROGRAMS.contains(&name),
    }
}

// `sed -n '10,40p' arquivo`: qualquer outra forma pode gravar ou executar.
fn prints_lines(args: &[String]) -> bool {
    let Some((flag, rest)) = args.split_first() else {
        return false;
    };
    let Some((script, files)) = rest.split_first() else {
        return false;
    };
    flag == "-n"
        && script.ends_with('p')
        && script.chars().all(|c| c.is_ascii_digit() || matches!(c, ',' | '$' | 'p' | ';' | '+' | ' '))
        && !files.iter().any(|file| file.starts_with('-'))
}

fn git_only_reads(program: &Program) -> bool {
    let Some((verb, rest)) = git_invocation(program.args) else {
        return false;
    };
    let overrides_config = program.args.iter().take_while(|arg| *arg != verb).any(|arg| arg == "-c" || arg.starts_with("--exec-path"));
    let runs_or_writes = rest.iter().any(|arg| arg.starts_with("--output") || arg.starts_with("--ext-diff") || arg.starts_with("-O") || arg.starts_with("--open-files"));
    READ_ONLY_GIT_VERBS.contains(&verb.as_str()) && !overrides_config && !runs_or_writes
}

pub(super) fn holds_secrets(path: &str) -> bool {
    let path = path.replace('\\', "/").to_lowercase();
    let file = path.rsplit('/').next().unwrap_or_default();
    SECRET_FILES.contains(&file)
        || SECRET_PREFIXES.iter().any(|prefix| file.starts_with(prefix))
        || SECRET_SUFFIXES.iter().any(|suffix| file.ends_with(suffix))
        || path.split('/').any(|part| {
            // `~/.s*h/` também chega às chaves.
            SECRET_FOLDERS.contains(&part) || (part.starts_with('.') && part.contains(GLOB_CHARS))
        })
}
