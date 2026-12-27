use serde_json::Value;

use crate::claude::app_command;

use super::broker::{COMMAND_FIELD, PATH_FIELD};
use super::command_risk::command_needs_attention;
use super::paths::{inside_any, normalize, normalized_root, resolve};

const PATH_ALT_FIELD: &str = "path";
const PROTOTYPE_COMMAND_PREFIX: &str = "prototype_";
const PROTOTYPE_COMMAND_HINTS: [&str; 3] = [PROTOTYPE_COMMAND_PREFIX, "vokia_temp_dir", "prototype.json"];

fn is_prototype_tool(tool: &str, input: &Value) -> bool {
    let lower = tool.trim().to_ascii_lowercase();
    lower.starts_with(PROTOTYPE_COMMAND_PREFIX)
        || lower.contains("__prototype_")
        || app_command(tool, input).is_some_and(|(command, _)| command.starts_with(PROTOTYPE_COMMAND_PREFIX))
}

// Ações diretamente ligadas a protótipos (tools prototype_*, arquivos nas pastas de protótipo/temp
// e comandos seguros sobre esses caminhos) ficam liberadas sem pedir confirmação ao usuário.
pub(super) fn is_prototype_allowed(
    tool: &str,
    input: &Value,
    in_prototype_mode: bool,
    always_prototype_roots: &[String],
    mode_prototype_roots: &[String],
    project_roots: &[String],
) -> bool {
    if is_prototype_tool(tool, input) {
        return true;
    }
    let proto_roots: Vec<String> = if in_prototype_mode {
        always_prototype_roots
            .iter()
            .chain(mode_prototype_roots.iter())
            .filter_map(|p| normalized_root(p))
            .collect()
    } else {
        always_prototype_roots
            .iter()
            .filter_map(|p| normalized_root(p))
            .collect()
    };
    if let Some(path) = input
        .get(PATH_FIELD)
        .or_else(|| input.get(PATH_ALT_FIELD))
        .and_then(Value::as_str)
    {
        return inside_any(&normalize(path), &proto_roots);
    }
    if !in_prototype_mode {
        return false;
    }
    let Some(command) = input.get(COMMAND_FIELD).and_then(Value::as_str) else {
        return false;
    };
    let project_roots = project_roots.iter().filter_map(|p| normalized_root(p));
    let all_roots: Vec<String> = project_roots.chain(proto_roots.iter().cloned()).collect();
    let base = all_roots.first().cloned().unwrap_or_default();
    touches_prototype(command, &proto_roots) && !command_needs_attention(command, &base, &all_roots)
}

fn touches_prototype(command: &str, proto_roots: &[String]) -> bool {
    let lower = command.to_lowercase();
    PROTOTYPE_COMMAND_HINTS.iter().any(|hint| lower.contains(hint))
        || command
            .split_whitespace()
            .map(|token| normalize(token.trim_matches(['"', '\''])))
            .any(|path| inside_any(&path, proto_roots))
}

// Sem pasta do projeto conhecida, nada é considerado seguro: o pedido segue para o usuário.
// Dentro dela, ler e escrever arquivos passa direto, assim como pesquisar na web.
pub(super) fn is_demanding(input: &Value, project_dir: Option<&str>, worktrees_dir: Option<&str>, extra_roots: &[String]) -> bool {
    let Some(project) = project_dir.and_then(normalized_root) else {
        return true;
    };
    let roots: Vec<String> = std::iter::once(project.clone())
        .chain(worktrees_dir.and_then(normalized_root))
        .chain(extra_roots.iter().filter_map(|p| normalized_root(p)))
        .collect();
    if let Some(path) = [PATH_FIELD, PATH_ALT_FIELD].iter().find_map(|field| input.get(field)).and_then(Value::as_str) {
        return !inside_any(&resolve(path, &project), &roots);
    }
    input
        .get(COMMAND_FIELD)
        .and_then(Value::as_str)
        .is_some_and(|command| command_needs_attention(command, &project, &roots))
}
