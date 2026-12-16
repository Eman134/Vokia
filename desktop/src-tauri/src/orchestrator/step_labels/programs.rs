use super::arg_extract::{extract_list_path, extract_read_file, extract_script_tool_file, extract_url_host_from_args};
use super::labels::format_file_label;
use super::sanitize::{sanitize_list_path, truncate_arg};
use super::shell_parse::normalize_program;

pub(super) fn classify_program_tokens(tokens: &[String], home: Option<&str>) -> Option<String> {
    let raw_prog = tokens.first()?;
    let prog = normalize_program(raw_prog);
    if prog.is_empty() {
        return None;
    }
    let args = &tokens[1..];
    match prog.as_str() {
        "git" => Some(classify_git(args)),
        "rg" | "grep" | "egrep" | "fgrep" | "ag" | "ack" | "git-grep" | "select-string"
        | "sls" | "findstr" => Some("Buscando texto nos arquivos".to_string()),
        "cat" | "head" | "tail" | "bat" | "less" | "more" | "type" | "get-content" | "gc" => {
            let file = extract_read_file(&prog, args);
            Some(match file {
                Some(path) => format_file_label("Lendo", "Lendo arquivo", &path),
                None => "Lendo arquivo".to_string(),
            })
        }
        "sed" | "awk" | "gawk" | "jq" => {
            let file = extract_script_tool_file(&prog, args);
            Some(match file {
                Some(path) => format_file_label("Lendo", "Lendo arquivo", &path),
                None => "Lendo arquivo".to_string(),
            })
        }
        "ls" | "dir" | "find" | "fd" | "tree" | "get-childitem" | "gci" => {
            let dir = extract_list_path(&prog, args);
            Some(match dir {
                Some(path) => {
                    let display = sanitize_list_path(&path, home);
                    if display.is_empty() {
                        "Listando arquivos".to_string()
                    } else {
                        format!("Listando {display}")
                    }
                }
                None => "Listando arquivos".to_string(),
            })
        }
        "curl" | "wget" | "invoke-webrequest" | "iwr" | "invoke-restmethod" | "irm" => {
            if let Some(host) = extract_url_host_from_args(&prog, args) {
                Some(format!("Acessando {}", truncate_arg(&host)))
            } else {
                Some(format!("Rodando {}", truncate_arg(&prog)))
            }
        }
        "cargo" => Some(classify_cargo(args)),
        "vokia-cli" | "vokia-cli.exe" => Some(classify_vokia_cli(args)),
        "npm" | "pnpm" | "yarn" | "bun" => Some(classify_node_pm(&prog, args)),
        "npx" | "pnpx" | "bunx" => Some(classify_npx(&prog, args, home)),
        "vitest" | "pytest" | "playwright" | "jest" | "mocha" | "ava" | "rspec" | "phpunit"
        | "ctest" => Some(format!("Rodando testes ({})", truncate_arg(&prog))),
        "go" => Some(classify_go(args)),
        "dotnet" => Some(classify_dotnet(args)),
        "python" | "python3" | "py" => Some(classify_python(&prog, args)),
        "tsc" | "rustc" | "make" | "cmake" | "ninja" | "gradle" | "gradlew" | "mvn" | "mvnw"
        | "esbuild" | "webpack" => Some(format!("Compilando ({})", truncate_arg(&prog))),
        "vite" => {
            if args.first().is_some_and(|a| a.eq_ignore_ascii_case("build")) {
                Some("Compilando (vite)".to_string())
            } else {
                Some("Rodando vite".to_string())
            }
        }
        _ => Some(format!("Rodando {}", truncate_arg(&prog))),
    }
}

pub(super) fn classify_vokia_cli(args: &[String]) -> String {
    let sub_raw = match args.first().map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("cmd") => args.get(1).map(|s| s.to_ascii_lowercase()),
        Some(other) => Some(other.to_string()),
        None => None,
    };
    let normalized = sub_raw
        .as_deref()
        .map(|s| s.replace('-', "_"))
        .unwrap_or_default();
    match normalized.as_str() {
        "commands" | "tools" | "app_commands_list" => "Listando comandos do Vokia".to_string(),
        "command_search" => "Buscando comandos do Vokia".to_string(),
        "list_projects" | "create_project" | "update_project" | "delete_project" => {
            "Consultando projetos".to_string()
        }
        "list_backlog" | "read_card" => "Lendo card do backlog".to_string(),
        "create_card" => "Criando card no backlog".to_string(),
        "move_card" | "move_backlog_item" => "Movendo card".to_string(),
        "update_card" | "update_backlog_item" | "backlog_add_label" | "backlog_remove_label"
        | "backlog_set_responsible" => "Atualizando card".to_string(),
        "backlog_archive_item" | "backlog_restore_item" | "backlog_delete_item" => {
            "Gerenciando card".to_string()
        }
        "submit_for_review" => "Enviando para revisão".to_string(),
        "save_item_plan" | "update_item_plan" | "import_plan" => "Gravando plano".to_string(),
        "set_criterion" | "artifact_set_criterion" => "Marcando critério".to_string(),
        "get_artifact" | "list_artifacts" | "create_artifact" | "update_artifact"
        | "delete_artifact" | "artifact" => "Acessando artefato".to_string(),
        "delegate" => "Delegando via Vokia".to_string(),
        "request_decision" | "answer_decision" | "dismiss_decision" => {
            "Tratando decisão".to_string()
        }
        "propose_request" => "Propondo card".to_string(),
        "memory_graph_query" | "get_context_graph" => "Consultando grafo".to_string(),
        "memory_graph_save" | "save_project_memory" => "Salvando no grafo".to_string(),
        "list_project_memories" | "list_learning_suggestions" | "apply_learning_suggestion"
        | "dismiss_learning_suggestion" | "run_memory_review" => "Gerenciando memórias".to_string(),
        "history_search" | "history_read" | "list_turn_work_steps" => {
            "Lendo histórico".to_string()
        }
        "web_search" => "Pesquisando na web".to_string(),
        "get_variables" | "set_variable" => "Atualizando variável".to_string(),
        "get_orchestration" | "list_agents" | "list_movements" => {
            "Consultando orquestração".to_string()
        }
        "post_channel_message" | "send_request" | "ask_btw" => "Enviando mensagem".to_string(),
        "" => "Executando Vokia".to_string(),
        other => format!("Vokia: {}", truncate_arg(other)),
    }
}

pub(super) fn classify_git(args: &[String]) -> String {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if matches!(
            arg,
            "-C" | "-c" | "--git-dir" | "--work-tree" | "--namespace" | "--super-prefix"
        ) {
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        let sub = arg.to_ascii_lowercase();
        if matches!(
            sub.as_str(),
            "status" | "diff" | "log" | "show" | "branch" | "blame"
        ) {
            return "Verificando git".to_string();
        }
        return "Rodando git".to_string();
    }
    "Rodando git".to_string()
}

pub(super) fn classify_cargo(args: &[String]) -> String {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if arg.starts_with('+') {
            i += 1;
            continue;
        }
        if matches!(arg, "--manifest-path" | "--color" | "-Z" | "--config") {
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        return match arg.to_ascii_lowercase().as_str() {
            "test" | "nextest" => "Rodando testes (cargo)".to_string(),
            "build" | "check" | "clippy" | "rustc" | "doc" => "Compilando (cargo)".to_string(),
            _ => "Rodando cargo".to_string(),
        };
    }
    "Rodando cargo".to_string()
}

pub(super) fn classify_node_pm(prog: &str, args: &[String]) -> String {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if matches!(arg, "--prefix" | "-C" | "--cwd" | "--dir" | "--filter" | "-F") {
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        let mut sub = arg.to_ascii_lowercase();
        if matches!(sub.as_str(), "run" | "run-script") {
            let mut j = i + 1;
            while j < args.len() && args[j].starts_with('-') {
                j += 1;
            }
            if let Some(script) = args.get(j) {
                sub = script.to_ascii_lowercase();
            }
        }
        if is_test_script(&sub) {
            return format!("Rodando testes ({prog})");
        }
        if is_build_script(&sub) {
            return format!("Compilando ({prog})");
        }
        return format!("Rodando {prog}");
    }
    format!("Rodando {prog}")
}

pub(super) fn classify_npx(prog: &str, args: &[String], home: Option<&str>) -> String {
    let mut i = 0;
    while i < args.len() {
        let arg = args[i].as_str();
        if matches!(arg, "-p" | "--package" | "-c" | "--call") {
            i += 2;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        return classify_program_tokens(&args[i..], home)
            .unwrap_or_else(|| format!("Rodando {prog}"));
    }
    format!("Rodando {prog}")
}

pub(super) fn classify_go(args: &[String]) -> String {
    match args.first().map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("test") => "Rodando testes (go)".to_string(),
        Some("build" | "vet") => "Compilando (go)".to_string(),
        _ => "Rodando go".to_string(),
    }
}

pub(super) fn classify_dotnet(args: &[String]) -> String {
    match args.first().map(|s| s.to_ascii_lowercase()).as_deref() {
        Some("test") => "Rodando testes (dotnet)".to_string(),
        Some("build") => "Compilando (dotnet)".to_string(),
        _ => "Rodando dotnet".to_string(),
    }
}

pub(super) fn classify_python(prog: &str, args: &[String]) -> String {
    for idx in 0..args.len() {
        if args[idx] == "-m" {
            if let Some(module) = args.get(idx + 1) {
                let lower = module.to_ascii_lowercase();
                if matches!(lower.as_str(), "pytest" | "unittest") {
                    return format!("Rodando testes ({lower})");
                }
            }
        }
    }
    format!("Rodando {prog}")
}

pub(super) fn is_test_script(sub: &str) -> bool {
    matches!(
        sub,
        "test" | "t" | "vitest" | "jest" | "playwright" | "e2e" | "spec"
    ) || sub.starts_with("test:")
        || sub.starts_with("test-")
}

pub(super) fn is_build_script(sub: &str) -> bool {
    matches!(sub, "build" | "typecheck" | "tsc" | "compile")
        || sub.starts_with("build:")
        || sub.starts_with("build-")
}
