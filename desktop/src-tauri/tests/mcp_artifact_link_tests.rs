use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use super::support::{run, use_fake_claude, FakeCli};

const PAGE_TITLE: &str = "Guia de cache";
const PAGE_MARKER: &str = "O cache expira depois de cinco minutos";
const AGENT_ANSWER: &str = "Resumo do agente: o cache dura cinco minutos.";
const AGENT_TAB_ID: &str = "agent-complement";
const LONG_PAGE_CHARS: usize = 120_000;

static VISITS: AtomicU32 = AtomicU32::new(0);

struct Site {
    base: String,
    handle: tokio::task::JoinHandle<()>,
}

impl Drop for Site {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

fn serve_site() -> Site {
    use axum::http::StatusCode;
    use axum::response::Html;
    use axum::routing::get;
    let page = format!(
        "<!doctype html><html><head><title>{PAGE_TITLE}</title></head><body><main><article><h1>{PAGE_TITLE}</h1><p>{PAGE_MARKER}, e depois disso a leitura volta ao banco de dados do projeto.</p></article></main></body></html>"
    );
    let router = axum::Router::new()
        .route("/guia", get(move || async move { Html(page) }))
        .route("/bloqueado", get(|| async { (StatusCode::FORBIDDEN, "negado") }))
        .route("/volta", get(|| async {
            if VISITS.fetch_add(1, Ordering::SeqCst) == 0 {
                return Err((StatusCode::FORBIDDEN, "negado"));
            }
            Ok(Html("<html><head><title>Voltou</title></head><body><main><p>Agora a pagina abriu e tem um texto de verdade para ler.</p></main></body></html>"))
        }))
        .route("/longa", get(|| async {
            Html(format!("<html><head><title>Longa</title></head><body><main><p>{}</p></main></body></html>", "palavra ".repeat(LONG_PAGE_CHARS / 8)))
        }))
        .route("/navegador", get(|| async {
            Html("<html><head><title>App</title><script src=\"/a.js\"></script></head><body><main><h1>Browser not supported</h1><p>We recommend using one of the following browsers to open this application on your computer.</p></main></body></html>")
        }));
    run(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        Site { base, handle }
    })
}

fn accepted(world: &World, who: &Caller, name: &str, arguments: Value) -> Value {
    let outcome = world.command(who, name, arguments);
    assert!(!outcome.is_error, "{name}: {}", outcome.text);
    serde_json::from_str(&outcome.text).unwrap_or_else(|error| panic!("{name}: {error}: {}", outcome.text))
}

fn import(world: &World, who: &Caller, url: &str) -> Value {
    accepted(world, who, "import_artifact_link", json!({ "projectId": who.project_id, "url": url }))
}

#[test]
fn link_importado_guarda_a_url_o_titulo_e_o_conteudo_extraido() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();
    let url = format!("{}/guia", site.base);

    let artifact = import(&world, &argo, &url);

    assert_eq!(artifact["kind"], "link");
    assert_eq!(artifact["title"], PAGE_TITLE);
    assert_eq!(artifact["sourceUrl"], url);
    assert_eq!(artifact["author"], "argo");
    assert!(artifact.get("extractionError").is_none(), "{artifact}");
    let body = artifact["body"].as_str().unwrap();
    assert!(body.contains(PAGE_MARKER), "{body}");
    assert!(!body.starts_with("---"), "o front matter do leitor não faz parte do conteúdo: {body}");

    let listed = accepted(&world, &argo, "list_artifacts", json!({ "projectId": project }));
    assert_eq!(listed[0]["sourceUrl"], url);
    let copy = accepted(&world, &argo, "duplicate_artifact", json!({ "projectId": project, "id": artifact["id"] }));
    assert_eq!(copy["sourceUrl"], url);
}

#[test]
fn pagina_que_nao_pode_ser_lida_ainda_vira_artefato_com_o_motivo() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();
    let url = format!("{}/bloqueado", site.base);

    let artifact = import(&world, &argo, &url);

    assert_eq!(artifact["title"], url);
    assert_eq!(artifact["body"], "");
    assert!(artifact["extractionError"].as_str().unwrap().contains("403"), "{artifact}");
    let triage = world.command(&argo, "triage_artifact", json!({ "projectId": project, "id": artifact["id"] }));
    assert!(triage.is_error, "sem conteúdo não há o que triar: {}", triage.text);
}

#[test]
fn enderecos_que_nao_sao_http_sao_recusados_sem_criar_artefato() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    for url in ["javascript:alert(1)", "file:///C:/Windows/win.ini", "nem parece link", ""] {
        let outcome = world.command(&argo, "import_artifact_link", json!({ "projectId": project, "url": url }));
        assert!(outcome.is_error, "{url} deveria ser recusado: {}", outcome.text);
    }
    let without_url = world.command(
        &argo,
        "create_artifact",
        json!({ "projectId": project, "kind": "link", "title": "Sem endereço" }),
    );
    assert!(without_url.is_error && without_url.text.contains("sourceUrl"), "{}", without_url.text);
    assert!(world.db().list_artifact_summaries(project).unwrap().is_empty());
}

#[test]
fn triagem_grava_o_texto_do_agente_em_aba_propria_e_preserva_o_original() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let cli = FakeCli::new(AGENT_ANSWER);
    use_fake_claude(&world.app, &cli.program);
    let site = serve_site();
    let artifact = import(&world, &argo, &format!("{}/guia", site.base));
    let request = json!({ "projectId": project, "id": artifact["id"], "instructions": "Diga quanto dura o cache" });

    let first = accepted(&world, &argo, "triage_artifact", request.clone());
    let again = accepted(&world, &argo, "triage_artifact", request);

    for triaged in [&first, &again] {
        let tabs = triaged["tabs"].as_array().unwrap();
        assert_eq!(tabs.len(), 2, "repetir a triagem troca a aba em vez de empilhar: {triaged}");
        assert_eq!(tabs[0]["body"], artifact["body"]);
        assert_eq!(tabs[1]["id"], AGENT_TAB_ID);
        assert_eq!(tabs[1]["body"], AGENT_ANSWER);
        assert_eq!(triaged["body"], artifact["body"]);
    }
    let id = artifact["id"].as_str().unwrap();
    assert_eq!(world.db().list_artifact_versions(project, id).unwrap().len(), 1, "a triagem anterior fica no histórico");
}

#[test]
fn triagem_nao_le_arquivo_fora_do_projeto() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let outside = world.dir.join("segredo.txt");
    std::fs::write(&outside, "senha").unwrap();
    let artifact = accepted(
        &world,
        &argo,
        "create_artifact",
        json!({ "projectId": project, "kind": "arquivo", "title": "Segredo", "filePath": outside.to_string_lossy() }),
    );

    let outcome = world.command(&argo, "triage_artifact", json!({ "projectId": project, "id": artifact["id"] }));

    assert!(outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("projeto"), "{}", outcome.text);
}

#[test]
fn pagina_acima_do_limite_guarda_o_que_cabe_e_avisa_que_foi_cortada() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();

    let artifact = import(&world, &argo, &format!("{}/longa", site.base));

    assert!(artifact["body"].as_str().unwrap().chars().count() > 90_000, "o corte antigo era de 40 mil");
    assert!(artifact["extractionError"].as_str().unwrap().contains("100000"), "{}", artifact["extractionError"]);
}

#[test]
fn aviso_de_navegador_nao_suportado_conta_como_falha_de_extracao() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();

    let artifact = import(&world, &argo, &format!("{}/navegador", site.base));

    assert_eq!(artifact["body"], "");
    assert!(artifact["extractionError"].as_str().unwrap().contains("JavaScript"), "{artifact}");
}

#[test]
fn motivo_da_falha_segue_o_idioma_do_app() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.db().save_setting("app_language", "en-US").unwrap();
    let site = serve_site();

    let artifact = import(&world, &argo, &format!("{}/bloqueado", site.base));

    assert!(artifact["extractionError"].as_str().unwrap().contains("seems to block"), "{artifact}");
}

#[test]
fn mesmo_endereco_nao_duplica_e_nova_leitura_recupera_o_link_que_falhou() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();
    let url = format!("{}/volta", site.base);
    let failed = import(&world, &argo, &url);
    assert_eq!(failed["body"], "");

    let recovered = accepted(&world, &argo, "refresh_artifact_link", json!({ "projectId": project, "id": failed["id"] }));
    let again = import(&world, &argo, &url);

    assert_eq!(recovered["title"], "Voltou");
    assert!(recovered["body"].as_str().unwrap().contains("texto de verdade"));
    assert!(recovered.get("extractionError").is_none(), "{recovered}");
    assert_eq!(again["id"], failed["id"]);
    assert_eq!(world.db().list_artifact_summaries(project).unwrap().len(), 1);
}

#[test]
fn conteudo_colado_a_mao_encerra_o_aviso_de_falha() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();
    let artifact = import(&world, &argo, &format!("{}/bloqueado", site.base));
    let update = |patch: Value| {
        let mut arguments = json!({ "projectId": project, "id": artifact["id"] });
        arguments.as_object_mut().unwrap().extend(patch.as_object().unwrap().clone());
        accepted(&world, &argo, "update_artifact", arguments)
    };

    assert!(update(json!({ "title": "Outro nome" })).get("extractionError").is_some());
    assert!(update(json!({ "body": "colado" })).get("extractionError").is_none());
}

#[test]
fn busca_acha_o_endereco_e_o_complemento_do_agente() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let cli = FakeCli::new("Zebrafone aparece só no complemento.");
    use_fake_claude(&world.app, &cli.program);
    let site = serve_site();
    let artifact = import(&world, &argo, &format!("{}/guia", site.base));
    accepted(&world, &argo, "triage_artifact", json!({ "projectId": project, "id": artifact["id"] }));

    for term in ["zebrafone", "guia", "expira"] {
        let found = accepted(&world, &argo, "global_search", json!({ "query": term, "projectId": project }));
        assert!(found.to_string().contains(artifact["id"].as_str().unwrap()), "{term}: {found}");
    }
}

#[test]
fn triagem_recusa_provedor_que_nao_desliga_as_ferramentas() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let cli = FakeCli::new(AGENT_ANSWER);
    use_fake_claude(&world.app, &cli.program);
    let providers = world.app.state::<crate::providers::ProviderRegistry>();
    let mut provider = providers.get("claude").unwrap();
    provider.protocol = crate::providers::ProviderProtocol::GenericCli;
    providers.save_provider(provider).unwrap();
    let site = serve_site();
    let artifact = import(&world, &argo, &format!("{}/guia", site.base));

    let outcome = world.command(&argo, "triage_artifact", json!({ "projectId": project, "id": artifact["id"] }));

    assert!(outcome.is_error && outcome.text.contains("sem ferramentas"), "{}", outcome.text);
}

#[test]
fn excluir_apaga_a_copia_do_vokia_so_quando_ninguem_mais_usa() {
    use crate::commands::artifacts::{artifact_files_dir, delete_artifact_exec, ArtifactRefArgs};

    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let dir = artifact_files_dir(world.app.handle(), project).unwrap();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::create_dir_all(&world.dir).unwrap();
    let copy = dir.join("abcd1234-notas.txt");
    let original = world.dir.join("do-usuario.txt");
    std::fs::write(&copy, "copia").unwrap();
    std::fs::write(&original, "original").unwrap();
    let create = |path: &std::path::Path| {
        accepted(
            &world,
            &argo,
            "create_artifact",
            json!({ "projectId": project, "kind": "arquivo", "title": "Notas", "filePath": path.to_string_lossy() }),
        )
    };
    let delete = |artifact: &Value| {
        let args = ArtifactRefArgs { project_id: project, id: artifact["id"].as_str().unwrap().to_string() };
        delete_artifact_exec(world.app.handle(), args).unwrap();
    };
    let first = create(&copy);
    let duplicate = accepted(&world, &argo, "duplicate_artifact", json!({ "projectId": project, "id": first["id"] }));

    delete(&create(&original));
    assert!(original.exists(), "arquivo do usuário nunca é apagado");
    delete(&first);
    assert!(copy.exists(), "a duplicata ainda usa a cópia");
    delete(&duplicate);
    assert!(!copy.exists());
}
