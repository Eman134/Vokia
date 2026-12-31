use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};

use super::backlog_tests::{world, Caller, World};
use super::support::{run, send, Request};
use super::ToolScope;
use crate::commands::dispatcher::{command_domain, list_commands_for_locale};
use crate::db::NewProject;
use crate::i18n::Locale;

static NEXT_TREE: AtomicU32 = AtomicU32::new(0);

const COMMAND: &str = "search_workspace_files";
const TARGET: &str = "localizar_alvo";
const MANY_HITS: &str = "needle_cap";
const MANY_FILES: usize = 150;
const HARD_MAX_RESULTS: usize = 100;
const DEFAULT_MAX_RESULTS: usize = 60;
const MAX_MATCHES_PER_FILE: usize = 3;
const MAX_SNIPPET_CHARS: usize = 120;
const OVER_FILE_LIMIT_BYTES: usize = 512 * 1024 + 1;

struct Tree {
    world: World,
    root: PathBuf,
    project_id: i64,
    leader: Caller,
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn write(root: &PathBuf, relative: &str, content: impl AsRef<[u8]>) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("pasta pai")).expect("pasta criada");
    fs::write(path, content).expect("arquivo escrito");
}

fn tree() -> Tree {
    let root = crate::test_dirs::temp_dir().join(format!(
        "vokia-search-tree-{}-{}",
        std::process::id(),
        NEXT_TREE.fetch_add(1, Ordering::SeqCst)
    ));
    fs::create_dir_all(&root).expect("raiz do projeto");
    write(&root, "src/alvo.rs", format!("pub fn {TARGET}() {{}}\n"));
    write(
        &root,
        "src/chamador.rs",
        format!("fn principal() {{\n    {TARGET}();\n}}\n"),
    );
    write(
        &root,
        "src/longa.rs",
        format!("// {TARGET} {}\n", "x".repeat(300)),
    );
    write(&root, "src/repetido.txt", "triplo\ntriplo\ntriplo\ntriplo\ntriplo\n");
    let mut big = format!("{TARGET}\n").into_bytes();
    big.resize(OVER_FILE_LIMIT_BYTES, b'a');
    write(&root, "grande.txt", big);
    write(&root, "binario.dat", [b'\0', b'a', b'b']);
    write(&root, "node_modules/pkg/index.js", format!("{TARGET}\n"));
    write(&root, "target/debug/out.txt", format!("{TARGET}\n"));
    for index in 0..MANY_FILES {
        write(&root, &format!("muitos/f{index:03}.txt"), format!("{MANY_HITS}\n"));
    }
    let world = world();
    let project_id = world
        .db()
        .insert_project(&NewProject {
            name: "busca",
            symbol: "folder",
            description: "",
            path: &root.to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto criado")
        .id;
    let leader = world.leader(project_id);
    Tree {
        world,
        root,
        project_id,
        leader,
    }
}

impl Tree {
    fn search(&self, arguments: Value) -> Result<Value, String> {
        let outcome = self.world.command(&self.leader, COMMAND, arguments);
        if outcome.is_error {
            return Err(outcome.text);
        }
        Ok(serde_json::from_str(&outcome.text).expect("o retorno é JSON"))
    }

    fn query(&self, query: &str) -> Value {
        self.search(json!({ "projectId": self.project_id, "query": query }))
            .expect("busca ok")
    }

    fn query_max(&self, query: &str, max_results: Value) -> Value {
        self.search(json!({ "projectId": self.project_id, "query": query, "maxResults": max_results }))
            .expect("busca ok")
    }
}

fn matches_of(outcome: &Value) -> &Vec<Value> {
    outcome["matches"].as_array().expect("matches")
}

fn paths_of(outcome: &Value) -> Vec<&str> {
    matches_of(outcome)
        .iter()
        .map(|hit| hit.as_str().expect("linha compacta"))
        .map(|line| line.split_once(':').map_or(line, |(path, _)| path))
        .collect()
}

#[test]
fn trecho_longo_e_cortado_com_reticencias_para_poupar_tokens() {
    let tree = tree();
    let outcome = tree.query(TARGET);
    let snippet = matches_of(&outcome)
        .iter()
        .filter_map(Value::as_str)
        .find_map(|line| line.strip_prefix("src/longa.rs:1: "))
        .expect("arquivo de linha longa");
    assert_eq!(snippet.chars().count(), MAX_SNIPPET_CHARS + 1);
    assert!(snippet.ends_with('…'), "{snippet}");
}

#[test]
fn pasta_ignorada_e_arquivo_grande_ou_binario_nao_geram_resultado() {
    let tree = tree();
    let outcome = tree.query(TARGET);
    let paths = paths_of(&outcome);
    for forbidden in ["node_modules/pkg/index.js", "target/debug/out.txt", "grande.txt", "binario.dat"] {
        assert!(!paths.contains(&forbidden), "{forbidden} não deveria aparecer: {paths:?}");
    }
}

#[test]
fn nome_de_arquivo_tambem_casa_e_vem_sem_linha_nem_trecho() {
    let tree = tree();
    let outcome = tree.query("chamador");
    assert_eq!(matches_of(&outcome)[0], "src/chamador.rs");
}

#[test]
fn simbolo_inexistente_devolve_lista_vazia_sem_truncar() {
    let tree = tree();
    let outcome = tree.query("simbolo_que_nao_existe_em_lugar_nenhum");
    assert_eq!(matches_of(&outcome).len(), 0);
    assert_eq!(outcome["truncated"], false);
    assert_eq!(outcome["scanLimitReached"], false);
}

#[test]
fn consulta_em_branco_devolve_o_retorno_vazio_do_contrato() {
    let tree = tree();
    let outcome = tree.query("   ");
    assert_eq!(
        outcome,
        json!({ "matches": [], "truncated": false, "scanLimitReached": false, "scannedFiles": 0, "skippedFiles": 0 })
    );
}

#[test]
fn limite_de_trechos_por_arquivo_marca_truncamento() {
    let tree = tree();
    let outcome = tree.query("triplo");
    let expected: Vec<String> = (1..=MAX_MATCHES_PER_FILE)
        .map(|line| format!("src/repetido.txt:{line}: triplo"))
        .collect();
    assert_eq!(outcome["matches"], json!(expected));
    assert_eq!(outcome["truncated"], true);
}

#[test]
fn max_results_zero_vira_um_e_acima_de_100_vira_100_sempre_com_truncamento() {
    let tree = tree();
    let zero = tree.query_max(MANY_HITS, json!(0));
    assert_eq!(matches_of(&zero).len(), 1);
    assert_eq!(zero["truncated"], true);

    let above = tree.query_max(MANY_HITS, json!(500));
    assert_eq!(matches_of(&above).len(), HARD_MAX_RESULTS);
    assert_eq!(above["truncated"], true);

    let exact = tree.query_max(MANY_HITS, json!(7));
    assert_eq!(matches_of(&exact).len(), 7);
    assert_eq!(exact["truncated"], true);
}

#[test]
fn max_results_ausente_ou_nulo_usa_o_padrao_de_60() {
    let tree = tree();
    let omitted = tree.query(MANY_HITS);
    assert_eq!(matches_of(&omitted).len(), DEFAULT_MAX_RESULTS);
    assert_eq!(omitted["truncated"], true);

    let null = tree.query_max(MANY_HITS, Value::Null);
    assert_eq!(matches_of(&null).len(), DEFAULT_MAX_RESULTS);
}

#[test]
fn argumentos_invalidos_voltam_com_o_detalhe_do_serde() {
    let tree = tree();
    let missing_query = tree
        .search(json!({ "projectId": tree.project_id }))
        .expect_err("query é obrigatória");
    assert!(missing_query.contains("query"), "{missing_query}");

    let wrong_type = tree
        .search(json!({ "projectId": tree.project_id, "query": "x", "maxResults": "muitos" }))
        .expect_err("maxResults é inteiro");
    assert!(wrong_type.contains("maxResults") || wrong_type.contains("integer"), "{wrong_type}");

    let negative = tree
        .search(json!({ "projectId": tree.project_id, "query": "x", "maxResults": -3 }))
        .expect_err("maxResults negativo é inválido");
    assert!(!negative.is_empty());
}

#[test]
fn raiz_fora_do_projeto_e_recusada() {
    let tree = tree();
    let outside = crate::test_dirs::temp_dir();
    let error = tree
        .search(json!({ "projectId": tree.project_id, "query": TARGET, "rootPath": outside.to_string_lossy() }))
        .expect_err("rootPath fora do projeto");
    assert!(!error.is_empty());
}

#[test]
fn chamada_pela_tool_app_command_call_devolve_o_mesmo_contrato() {
    let tree = tree();
    let outcome = tree.world.call(
        &tree.leader,
        "app_command_call",
        json!({ "name": COMMAND, "arguments": { "projectId": tree.project_id, "query": TARGET } }),
    );
    assert!(!outcome.is_error, "{}", outcome.text);
    let parsed: Value = serde_json::from_str(&outcome.text).expect("JSON");
    assert_eq!(parsed, tree.query(TARGET));
}

#[test]
fn agente_executor_alcanca_a_busca_por_app_command_call() {
    let tree = tree();
    let worker = tree
        .world
        .agent_with_scope("flint", "Flint", tree.project_id, ToolScope::Worker);
    let outcome = tree.world.call(
        &worker,
        "app_command_call",
        json!({ "name": COMMAND, "arguments": { "projectId": tree.project_id, "query": TARGET } }),
    );
    assert!(
        !outcome.is_error,
        "agente executor não alcança a busca de código: {}",
        outcome.text
    );
    let parsed: Value = serde_json::from_str(&outcome.text).expect("JSON");
    assert_eq!(parsed["matches"].as_array().map(Vec::len), Some(3));
}

#[test]
fn catalogo_publica_a_busca_com_schema_igual_ao_que_a_struct_consome() {
    assert_eq!(command_domain(COMMAND), Some("search"));
    for locale in [Locale::PtBr, Locale::EnUs] {
        let command = list_commands_for_locale(Some("search"), locale)
            .into_iter()
            .find(|command| command["name"] == COMMAND)
            .expect("comando no catálogo");
        let schema = command["inputSchema"].clone();
        let properties = schema["properties"].as_object().expect("properties");
        let mut names: Vec<&str> = properties.keys().map(String::as_str).collect();
        names.sort_unstable();
        assert_eq!(names, ["maxResults", "projectId", "query", "rootPath"]);
        assert_eq!(schema["required"], json!(["projectId", "query"]));
    }
}

#[test]
fn comando_aparece_em_commands_list_e_fora_de_tools_list() {
    let tree = tree();
    let listed = |method: &str, params: Value| {
        let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
        run(send(
            tree.world.port,
            &Request::post(tree.world.port, &tree.leader.token, body),
        ))
        .json()
    };
    let commands = listed("commands/list", json!({ "domain": "search" }));
    let entry = commands["result"]["commands"]
        .as_array()
        .expect("commands")
        .iter()
        .find(|command| command["name"] == COMMAND)
        .cloned()
        .expect("search_workspace_files em commands/list");
    assert!(!entry["when_to_use"].as_str().unwrap_or_default().is_empty());

    let tools = listed("tools/list", json!({}));
    let names: Vec<&str> = tools["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .filter_map(|tool| tool["name"].as_str())
        .collect();
    assert!(!names.contains(&COMMAND), "{names:?}");
}

fn find_symbol(tree: &Tree, symbol: &str) -> Value {
    let outcome = tree.world.command(
        &tree.leader,
        "find_symbol",
        json!({ "projectId": tree.project_id, "symbol": symbol }),
    );
    assert!(!outcome.is_error, "{}", outcome.text);
    serde_json::from_str(&outcome.text).expect("o retorno é JSON")
}

#[test]
fn find_symbol_localiza_definicao_e_chamador_em_uma_chamada_e_reindexa_so_o_editado() {
    let tree = tree();
    let first = find_symbol(&tree, TARGET);
    assert_eq!(first["definitions"].as_array().map(Vec::len), Some(1));
    assert_eq!(first["definitions"][0]["relativePath"], "src/alvo.rs");
    assert_eq!(first["definitions"][0]["kind"], "fn");
    assert_eq!(paths_in(&first, "callers"), ["src/chamador.rs", "src/longa.rs"]);
    assert_eq!(first["callersMatch"], "textual");
    assert_eq!(first["truncated"], false);

    let cached = find_symbol(&tree, TARGET);
    assert_eq!(cached["reindexedFiles"], 0);
    assert_eq!(cached["definitions"], first["definitions"]);
    assert_eq!(cached["callers"], first["callers"]);

    write(&tree.root, "src/chamador.rs", "fn principal() {}\n");
    let edited = find_symbol(&tree, TARGET);
    assert_eq!(edited["reindexedFiles"], 1);
    assert_eq!(paths_in(&edited, "callers"), ["src/longa.rs"]);
}

fn paths_in<'a>(outcome: &'a Value, list: &str) -> Vec<&'a str> {
    outcome[list]
        .as_array()
        .expect("lista")
        .iter()
        .map(|hit| hit["relativePath"].as_str().expect("relativePath"))
        .collect()
}

#[derive(Default)]
struct Cost {
    calls: usize,
    bytes: usize,
}

impl Tree {
    fn measured(&self, cost: &mut Cost, command: &str, arguments: Value) -> Value {
        let outcome = self.world.command(&self.leader, command, arguments);
        assert!(!outcome.is_error, "{}", outcome.text);
        cost.calls += 1;
        cost.bytes += outcome.text.len();
        serde_json::from_str(&outcome.text).expect("o retorno é JSON")
    }

    // Sem busca, só lendo todos os arquivos se garante que nenhum chamador ficou de fora.
    fn locate_by_browsing(&self, cost: &mut Cost, dir: Option<&str>, found: &mut Vec<String>) {
        let entries = self.measured(
            cost,
            "list_workspace_dir",
            json!({ "projectId": self.project_id, "relativePath": dir }),
        );
        for entry in entries.as_array().expect("entradas") {
            let path = entry["relativePath"].as_str().expect("relativePath");
            if entry["isDir"] == true {
                self.locate_by_browsing(cost, Some(path), found);
            } else if path.ends_with(".rs") {
                let file = self.measured(
                    cost,
                    "read_workspace_file",
                    json!({ "projectId": self.project_id, "relativePath": path }),
                );
                if file.to_string().contains(TARGET) {
                    found.push(path.to_string());
                }
            }
        }
    }
}

#[test]
fn tarefa_de_referencia_cai_de_varias_chamadas_para_uma() {
    let tree = tree();
    let mut before = Cost::default();
    let mut found = Vec::new();
    tree.locate_by_browsing(&mut before, None, &mut found);
    found.sort();

    let mut after = Cost::default();
    let outcome = tree.measured(
        &mut after,
        "find_symbol",
        json!({ "projectId": tree.project_id, "symbol": TARGET }),
    );
    let mut located = paths_in(&outcome, "definitions");
    located.extend(paths_in(&outcome, "callers"));
    located.sort_unstable();

    assert_eq!(located, found);
    assert_eq!(after.calls, 1);
    assert!(before.calls > after.calls);
    assert!(before.bytes > after.bytes);
    println!(
        "antes: {} chamadas, {} bytes; depois: {} chamada, {} bytes",
        before.calls, before.bytes, after.calls, after.bytes
    );
}

#[test]
fn find_symbol_trata_inexistente_teto_pasta_ignorada_e_arquivo_grande() {
    let tree = tree();
    write(&tree.root, "node_modules/pkg/dep.rs", format!("fn {TARGET}() {{}}\n"));
    write(
        &tree.root,
        "src/enorme.rs",
        format!("fn {TARGET}() {{}}\n{}", " ".repeat(OVER_FILE_LIMIT_BYTES)),
    );

    let missing = find_symbol(&tree, "nao_existe");
    assert_eq!(missing["definitions"], json!([]));
    assert_eq!(missing["callers"], json!([]));
    assert_eq!(missing["truncated"], false);

    let found = find_symbol(&tree, TARGET);
    assert_eq!(paths_in(&found, "definitions"), ["src/alvo.rs"]);
    assert_eq!(found["skippedFiles"], 1);

    let mut cost = Cost::default();
    let capped = tree.measured(
        &mut cost,
        "find_symbol",
        json!({ "projectId": tree.project_id, "symbol": TARGET, "maxResults": 0, "maxFiles": null }),
    );
    assert_eq!(paths_in(&capped, "callers").len(), 1);
    assert_eq!(capped["truncated"], true);

    let partial = tree.measured(
        &mut cost,
        "find_symbol",
        json!({ "projectId": tree.project_id, "symbol": TARGET, "maxFiles": 1 }),
    );
    assert_eq!(partial["scanLimitReached"], true);
}

pub(super) fn vokia_cli_bin() -> PathBuf {
    if let Some(path) = option_env!("CARGO_BIN_EXE_vokia-cli") {
        let candidate = PathBuf::from(path);
        if candidate.exists() {
            return candidate;
        }
    }
    let bin_name = if cfg!(windows) { "vokia-cli.exe" } else { "vokia-cli" };
    if let Ok(target_dir) = std::env::var("CARGO_TARGET_DIR") {
        let candidate = PathBuf::from(target_dir).join("debug").join(bin_name);
        if candidate.exists() {
            return candidate;
        }
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent().and_then(|p| p.parent()) {
            let candidate = dir.join(bin_name);
            if candidate.exists() {
                return candidate;
            }
        }
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join("debug")
        .join(bin_name)
}

#[test]
fn vokia_cli_e_app_command_call_devolvem_o_mesmo_que_commands_call() {
    let tree = tree();
    let worker = tree
        .world
        .agent_with_scope("flint", "Flint", tree.project_id, ToolScope::Worker);
    let bin = vokia_cli_bin();
    // A primeira consulta indexa; as comparadas partem do mesmo cache.
    find_symbol(&tree, TARGET);

    for (command, arguments) in [
        ("find_symbol", json!({ "projectId": tree.project_id, "symbol": TARGET })),
        (COMMAND, json!({ "projectId": tree.project_id, "query": TARGET })),
    ] {
        let mut cost = Cost::default();
        let expected = tree.measured(&mut cost, command, arguments.clone());

        let through_tool = tree.world.call(
            &worker,
            "app_command_call",
            json!({ "name": command, "arguments": arguments }),
        );
        assert!(!through_tool.is_error, "{}", through_tool.text);
        let through_tool: Value = serde_json::from_str(&through_tool.text).expect("JSON");
        assert_eq!(through_tool, expected);

        let output = run(async {
            tokio::process::Command::new(&bin)
                .args(["cmd", command, "--json", &arguments.to_string()])
                .env("VOKIA_URL", tree.world.server.url())
                .env("VOKIA_TOKEN", tree.leader.token.as_str())
                .output()
                .await
        })
        .expect("vokia-cli executa");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success(),
            "{stdout}{}",
            String::from_utf8_lossy(&output.stderr)
        );
        println!("vokia-cli cmd {command}: {stdout}");
        assert!(stdout.contains("src/chamador.rs"), "{stdout}");
    }
}
