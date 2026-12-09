// Regra por prefixo não enxerga opções que gravam (`git diff --output`, `git branch novo`): esses comandos entram só na forma exata.
// Comandos de leitura irrestrita de caminho (`cat *`, `head *`, `tail *`, `ls *`) ficam fora: Read/Glob/Grep já cobrem o projeto.
// Scripts de build/test (`npm`, `cargo`) executam código do próprio repositório; isso é explicitado na UI do nível Liberado.
const ALLOWLIST: [&str; 22] = [
    "ls",
    "pwd",
    "git status",
    "git status *",
    "git log",
    "git log --oneline",
    "git diff",
    "git diff --stat",
    "git show",
    "git branch",
    "git branch --list",
    "git rev-parse *",
    "npm test *",
    "npm run test *",
    "npm run build *",
    "npm run typecheck *",
    "npm run lint *",
    "cargo test *",
    "cargo build *",
    "cargo check *",
    "cargo fmt --check",
    "cargo clippy *",
];
const PREFIX_SUFFIX: &str = " *";
// Encadeamento, redirecionamento, expansão e glob mudam o que roda: com qualquer um deles a regra por prefixo não vale.
const SHELL_SYNTAX: [char; 20] = [
    '|', '&', ';', '<', '>', '(', ')', '$', '`', '*', '?', '[', ']', '{', '}', '~', '!', '#', '\n', '\r',
];
const ASSIGNMENT: char = '=';

pub fn needs_shell(command: &str) -> bool {
    command.contains(SHELL_SYNTAX)
        || command
            .split_whitespace()
            .next()
            .is_some_and(|program| program.contains(ASSIGNMENT))
}

pub fn allowlisted(command: &str) -> bool {
    let command = command.trim();
    !needs_shell(command) && ALLOWLIST.iter().any(|pattern| matches(pattern, command))
}

fn matches(pattern: &str, command: &str) -> bool {
    match pattern.strip_suffix(PREFIX_SUFFIX) {
        Some(prefix) => command
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(' ')),
        None => command == pattern,
    }
}

#[cfg(test)]
#[path = "../../tests/shell_policy_tests.rs"]
mod tests;
