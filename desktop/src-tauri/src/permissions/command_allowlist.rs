use super::shell_policy::needs_shell;

// Regra por prefixo não enxerga opções que gravam (`git diff --output`, `git branch novo`): esses comandos entram só na forma exata.
// Comandos de leitura irrestrita de caminho (`cat *`, `head *`, `tail *`, `ls *`) ficam fora: Read/Glob/Grep já cobrem o projeto.
// Scripts de build/test (`npm`, `cargo`) executam código do próprio repositório; isso é explicitado na UI do nível Liberado.
const DEFAULT_PATTERNS: [&str; 22] = [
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
const WILDCARD: &str = "*";
pub const MAX_PATTERNS: usize = 200;
pub const MAX_PATTERN_CHARS: usize = 120;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllowlistError {
    TooMany,
    TooLong,
    // Só o curinga, ou nada antes dele: liberaria qualquer comando.
    NoCommand,
    // Encadeamento, redirecionamento ou expansão: a regra por prefixo não vale para eles.
    ShellSyntax,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandAllowlist {
    patterns: Vec<String>,
}

impl CommandAllowlist {
    pub fn defaults() -> Self {
        Self { patterns: default_patterns() }
    }

    // Lista salva pelo usuário; as entradas já passaram por `normalize_patterns` ao serem gravadas.
    pub fn from_patterns(patterns: Vec<String>) -> Self {
        Self { patterns }
    }

    pub fn patterns(&self) -> &[String] {
        &self.patterns
    }

    pub fn allows(&self, command: &str) -> bool {
        let command = command.trim();
        !needs_shell(command) && self.patterns.iter().any(|pattern| matches(pattern, command))
    }
}

pub fn default_patterns() -> Vec<String> {
    DEFAULT_PATTERNS.iter().map(|pattern| (*pattern).to_string()).collect()
}

fn matches(pattern: &str, command: &str) -> bool {
    match pattern.strip_suffix(PREFIX_SUFFIX) {
        Some(prefix) => command
            .strip_prefix(prefix)
            .is_some_and(|rest| rest.starts_with(' ')),
        None => command == pattern,
    }
}

fn normalize_pattern(raw: &str) -> Result<String, AllowlistError> {
    let pattern = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if pattern.chars().count() > MAX_PATTERN_CHARS {
        return Err(AllowlistError::TooLong);
    }
    let body = pattern.strip_suffix(PREFIX_SUFFIX).unwrap_or(&pattern);
    if body.is_empty() || body == WILDCARD {
        return Err(AllowlistError::NoCommand);
    }
    if needs_shell(body) {
        return Err(AllowlistError::ShellSyntax);
    }
    Ok(pattern)
}

// Espaços colapsados, vazios descartados e repetidas removidas; qualquer entrada inválida recusa a lista inteira.
pub fn normalize_patterns(raw: &[String]) -> Result<Vec<String>, AllowlistError> {
    let mut patterns: Vec<String> = Vec::with_capacity(raw.len());
    for entry in raw.iter().filter(|entry| !entry.trim().is_empty()) {
        let pattern = normalize_pattern(entry)?;
        if !patterns.contains(&pattern) {
            patterns.push(pattern);
        }
    }
    if patterns.len() > MAX_PATTERNS {
        return Err(AllowlistError::TooMany);
    }
    Ok(patterns)
}

#[cfg(test)]
#[path = "../../tests/command_allowlist_tests.rs"]
mod tests;
