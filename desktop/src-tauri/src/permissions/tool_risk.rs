// Programas que pedem atenção por si, onde quer que rodem: publicam, administram o sistema, baixam código ou perdem trabalho.
const EXECUTABLE_SUFFIXES: [&str; 4] = [".exe", ".cmd", ".bat", ".ps1"];
const SYSTEM_PROGRAMS: [&str; 24] = [
    "sudo", "su", "doas", "runas", "shutdown", "reboot", "reg", "regedit", "diskpart", "format", "mkfs", "dd", "schtasks", "crontab",
    "setx", "sc", "net", "netsh", "taskkill", "pkill", "killall", "stop-process", "stop-computer", "restart-computer",
];
const REMOTE_SHELLS: [&str; 8] = ["ssh", "scp", "sftp", "ftp", "rsync", "nc", "ncat", "telnet"];
const HTTP_CLIENTS: [&str; 7] = ["curl", "wget", "invoke-webrequest", "invoke-restmethod", "iwr", "irm", "http"];
const LOCAL_HOSTS: [&str; 4] = ["localhost", "127.0.0.1", "[::1]", "0.0.0.0"];
const CLOUD_PROGRAMS: [&str; 17] = [
    "vercel", "netlify", "firebase", "fly", "flyctl", "wrangler", "heroku", "railway", "gcloud", "aws", "az", "terraform", "pulumi",
    "ansible-playbook", "twine", "supabase", "serverless",
];
const KUBERNETES: [&str; 2] = ["kubectl", "helm"];
const KUBERNETES_READS: [&str; 9] = ["get", "describe", "logs", "diff", "explain", "version", "list", "status", "template"];
const CONTAINERS: [&str; 2] = ["docker", "podman"];
const CONTAINER_VERBS: [&str; 4] = ["push", "prune", "login", "swarm"];
const GITHUB_READS: [&str; 9] = ["view", "list", "ls", "status", "diff", "checks", "watch", "download", "clone"];
const GITHUB_API_WRITES: [&str; 7] = ["-X", "--method", "-f", "-F", "--field", "--raw-field", "--input"];

const PROJECT_MANAGERS: [&str; 9] = ["npm", "pnpm", "yarn", "bun", "cargo", "go", "uv", "poetry", "composer"];
const SYSTEM_MANAGERS: [&str; 13] =
    ["pip", "pip3", "pipx", "gem", "brew", "apt", "apt-get", "dnf", "pacman", "winget", "choco", "scoop", "snap"];
const SYSTEM_MANAGER_READS: [&str; 10] = ["list", "show", "search", "info", "freeze", "check", "outdated", "--version", "-v", "help"];
// Sem nome de pacote, instalar só restaura o que o projeto já declara.
const INSTALL_VERBS: [&str; 4] = ["install", "i", "add", "get"];
const FOREIGN_CODE_VERBS: [&str; 5] = ["dlx", "upgrade", "publish", "unpublish", "login"];
const RELEASE_SCRIPTS: [&str; 3] = ["publish", "deploy", "release"];
const VALUE_FLAGS: [&str; 9] =
    ["--prefix", "-C", "--dir", "--cwd", "-w", "--workspace", "--filter", "--manifest-path", "--loglevel"];

const GIT_VALUE_FLAGS: [&str; 6] = ["-C", "-c", "--git-dir", "--work-tree", "--namespace", "--exec-path"];

pub(super) struct Program<'a> {
    pub name: String,
    pub args: &'a [String],
}

impl<'a> Program<'a> {
    pub(super) fn new(path: &str, args: &'a [String]) -> Self {
        let lower = path.to_lowercase();
        let file = lower.rsplit(['/', '\\']).next().unwrap_or_default();
        let name = EXECUTABLE_SUFFIXES.iter().find_map(|suffix| file.strip_suffix(suffix)).unwrap_or(file);
        Program { name: name.to_string(), args }
    }

    fn has(&self, options: &[&str]) -> bool {
        self.args.iter().any(|arg| options.contains(&arg.as_str()))
    }

    // Argumentos que não são opção nem valor de opção: verbo, pacotes e alvos.
    fn plain_args(&self, value_flags: &[&str]) -> Vec<&'a str> {
        let mut plain = Vec::new();
        let mut args = self.args.iter();
        while let Some(arg) = args.next() {
            if value_flags.contains(&arg.as_str()) {
                args.next();
            } else if !arg.starts_with(['-', '+']) {
                plain.push(arg.as_str());
            }
        }
        plain
    }
}

pub(super) fn program_needs_attention(program: &Program) -> bool {
    let name = program.name.as_str();
    if SYSTEM_PROGRAMS.contains(&name) || REMOTE_SHELLS.contains(&name) || CLOUD_PROGRAMS.contains(&name) {
        return true;
    }
    if HTTP_CLIENTS.contains(&name) {
        return reaches_internet(program);
    }
    if PROJECT_MANAGERS.contains(&name) {
        return brings_or_publishes_code(program);
    }
    if SYSTEM_MANAGERS.contains(&name) {
        return !program.args.first().is_none_or(|verb| SYSTEM_MANAGER_READS.contains(&verb.to_lowercase().as_str()));
    }
    if KUBERNETES.contains(&name) {
        return program.plain_args(&["-n", "--namespace"]).first().is_some_and(|verb| !KUBERNETES_READS.contains(verb));
    }
    if CONTAINERS.contains(&name) {
        return program.has(&CONTAINER_VERBS);
    }
    match name {
        "git" => git_needs_attention(program),
        "gh" => github_needs_attention(program),
        // `npx -y` baixa e executa sem confirmar.
        "npx" | "bunx" => program.has(&["-y", "--yes"]),
        _ => false,
    }
}

fn reaches_internet(program: &Program) -> bool {
    let mut addresses = program.args.iter().filter(|arg| arg.contains("://") || is_local(arg)).peekable();
    addresses.peek().is_none() || addresses.any(|address| !is_local(address))
}

fn is_local(address: &str) -> bool {
    let lower = address.to_lowercase();
    let rest = lower.split_once("://").map_or(lower.as_str(), |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !authority.contains('@')
        && LOCAL_HOSTS.iter().any(|host| authority.strip_prefix(host).is_some_and(|port| port.is_empty() || port.starts_with(':')))
}

fn brings_or_publishes_code(program: &Program) -> bool {
    let plain = program.plain_args(&VALUE_FLAGS);
    let Some((verb, targets)) = plain.split_first() else {
        return false;
    };
    let releases = *verb == "run" && targets.first().is_some_and(|script| RELEASE_SCRIPTS.iter().any(|word| script.contains(word)));
    let system_pip = program.name == "uv" && *verb == "pip";
    releases
        || system_pip
        || FOREIGN_CODE_VERBS.contains(verb)
        || (INSTALL_VERBS.contains(verb) && (!targets.is_empty() || program.has(&["-g", "--global"])))
}

fn github_needs_attention(program: &Program) -> bool {
    let plain = program.plain_args(&["-R", "--repo"]);
    match plain.first() {
        None => false,
        Some(&"api") => program.args.iter().any(|arg| {
            GITHUB_API_WRITES.iter().any(|flag| arg == flag || arg.starts_with(&format!("{flag}=")) || (flag.len() == 2 && arg.starts_with(flag)))
        }),
        Some(&("status" | "search" | "help" | "version")) => false,
        Some(_) => plain.get(1).is_some_and(|verb| !GITHUB_READS.contains(verb)),
    }
}

// Verbo do git e os argumentos dele, sem as opções globais que vêm antes.
pub(super) fn git_invocation(mut args: &[String]) -> Option<(&String, &[String])> {
    while let Some(flag) = args.first().filter(|arg| arg.starts_with('-')) {
        let width = if GIT_VALUE_FLAGS.contains(&flag.as_str()) { 2 } else { 1 };
        args = args.get(width..).unwrap_or_default();
    }
    args.split_first()
}

// Enviar ao remoto, reescrever histórico e descartar trabalho que não está em commit nenhum.
fn git_needs_attention(program: &Program) -> bool {
    let Some((verb, rest)) = git_invocation(program.args) else {
        return false;
    };
    let has = |options: &[&str]| rest.iter().any(|arg| options.contains(&arg.as_str()));
    let short = |letter: char| rest.iter().any(|arg| arg.starts_with('-') && !arg.starts_with("--") && arg.contains(letter));
    match verb.as_str() {
        "push" | "filter-branch" | "filter-repo" | "update-ref" => true,
        "reset" => has(&["--hard", "--merge"]),
        "clean" => has(&["--force"]) || short('f'),
        "checkout" => has(&["--", ".", "--force"]) || short('f'),
        "switch" => has(&["--force", "--discard-changes"]) || short('f'),
        "restore" => !has(&["--staged", "-S"]) || has(&["--worktree", "-W"]),
        "branch" => short('D') || (has(&["--delete"]) && has(&["--force"])),
        "stash" => has(&["drop", "clear"]),
        "reflog" => has(&["expire", "delete"]),
        "worktree" => has(&["remove"]) && (has(&["--force"]) || short('f')),
        "remote" => has(&["add", "set-url"]),
        "config" => has(&["--global", "--system"]),
        _ => false,
    }
}
