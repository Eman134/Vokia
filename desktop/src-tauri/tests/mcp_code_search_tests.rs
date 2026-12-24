use std::fs;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};

use super::backlog_tests::{world, Caller, World};
use super::support::{run, send, Request};
use crate::db::NewProject;

const NEEDLE: &str = "resolve_widget";
const FILES_WITH_NEEDLE: usize = 4;
const SMALL_LIMIT: usize = 2;
const OVERSIZED_FILE_BYTES: usize = 600 * 1024;
static NEXT_PROJECT: AtomicU32 = AtomicU32::new(0);

fn project_with_sources(world: &World) -> i64 {
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-code-search-{}-{}",
        std::process::id(),
        NEXT_PROJECT.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("src")).expect("pasta de fontes");
    for index in 0..FILES_WITH_NEEDLE {
        fs::write(
            dir.join("src").join(format!("mod_{index}.rs")),
            format!("fn a() {{}}\nfn caller_{index}() {{ {NEEDLE}(); }}\n"),
        )
        .expect("fonte");
    }
    fs::write(dir.join("big.txt"), format!("{NEEDLE}{}", "x".repeat(OVERSIZED_FILE_BYTES)))
        .expect("arquivo grande");
    world
        .db()
        .insert_project(&NewProject {
            name: "busca",
            symbol: "folder",
            description: "",
            path: dir.to_str().expect("caminho utf-8"),
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto")
        .id
}

fn search(world: &World, who: &Caller, arguments: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/call", "params": { "name": "search_workspace_files", "arguments": arguments } });
    let reply = run(send(world.port, &Request::post(world.port, &who.token, body)));
    let json = reply.json();
    assert_eq!(json["result"]["isError"].as_bool(), Some(false), "{}", reply.body);
    let text = json["result"]["content"][0]["text"].as_str().expect("texto");
    serde_json::from_str(text).expect("JSON do resultado")
}

#[test]
fn busca_de_codigo_devolve_linhas_compactas_e_avisa_arquivos_nao_varridos() {
    let world = world();
    let project = project_with_sources(&world);
    let agent = world.agent("argo", "Argo", project);

    let report = search(&world, &agent, json!({ "projectId": project, "query": NEEDLE }));

    let matches = report["matches"].as_array().expect("matches");
    assert_eq!(matches.len(), FILES_WITH_NEEDLE);
    assert!(
        matches
            .iter()
            .any(|line| line.as_str() == Some(&format!("src/mod_1.rs:2: fn caller_1() {{ {NEEDLE}(); }}")))
    );
    assert_eq!(report["truncated"], false);
    assert_eq!(report["scanLimitReached"], false);
    assert_eq!(report["skippedFiles"], 1);
}

#[test]
fn busca_de_codigo_respeita_o_teto_e_indica_truncamento() {
    let world = world();
    let project = project_with_sources(&world);
    let agent = world.agent("argo", "Argo", project);

    let report = search(
        &world,
        &agent,
        json!({ "projectId": project, "query": NEEDLE, "maxResults": SMALL_LIMIT }),
    );

    assert_eq!(report["matches"].as_array().expect("matches").len(), SMALL_LIMIT);
    assert_eq!(report["truncated"], true);
}
