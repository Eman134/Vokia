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

#[cfg(test)]
#[path = "../../tests/shell_policy_tests.rs"]
mod tests;
