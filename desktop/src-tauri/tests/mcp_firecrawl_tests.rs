use std::time::Duration;

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, Outcome, World};
use super::support::{run, send, Request};
use super::*;
use crate::events::DecisionKind;
use crate::firecrawl::{self, FirecrawlConsent};
use crate::orchestrator::firecrawl_consent::{CONSENT_ALLOW, CONSENT_DENY};
use crate::permissions::PermissionLevel;
use crate::state::AppState;

const SCRAPE_URL: &str = "https://example.com";
const SCRAPED_MARKER: &str = "Example Domain";
const SEARCH_QUERY: &str = "Firecrawl";
// O pedido segue para a CLI do agente, que não existe no teste; só importa o consentimento gravado.
const ANSWER_GRACE: Duration = Duration::from_secs(10);

fn scrape_args() -> Value {
    scrape_url_args(SCRAPE_URL)
}

fn scrape_url_args(url: &str) -> Value {
    json!({ "tool": "firecrawl_scrape", "arguments": { "url": url } })
}

// Busca só existe na nuvem da Firecrawl: é o que exercita o consentimento.
fn search_args() -> Value {
    json!({ "tool": "firecrawl_search", "arguments": { "query": SEARCH_QUERY, "limit": 1 } })
}

fn consent(world: &World) -> FirecrawlConsent {
    firecrawl::load_settings(world.db()).consent
}

fn open_consents(world: &World) -> Vec<(u64, Vec<String>)> {
    world
        .app
        .state::<AppState>()
        .decisions
        .lock()
        .unwrap()
        .iter()
        .filter(|(_, decision)| decision.kind == DecisionKind::Consentimento)
        .map(|(id, decision)| (*id, decision.options.clone()))
        .collect()
}

// Mesmo transporte do `vokia-cli cmd`, usado por OpenCode, Antigravity e CLIs genéricas.
fn cli_call(world: &World, who: &Caller, name: &str, arguments: Value) -> Outcome {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": "commands/call", "params": { "name": name, "arguments": arguments } });
    let reply = run(send(world.port, &Request::post(world.port, &who.token, body)));
    let json = reply.json();
    Outcome {
        is_error: json["result"]["isError"].as_bool().unwrap_or(false),
        text: json["result"]["content"][0]["text"]
            .as_str()
            .unwrap_or_default()
            .to_string(),
    }
}

fn answer_as_user(world: &World, id: u64, answer: &str) {
    let app = world.app.handle().clone();
    let answer = answer.to_string();
    run(async move {
        let state = app.state::<AppState>();
        let _ = tokio::time::timeout(
            ANSWER_GRACE,
            crate::orchestrator::answer_decision(&app, &state, id, &answer),
        )
        .await;
    });
}

#[test]
fn primeiro_uso_abre_uma_unica_decisao_de_consentimento_para_todos_os_agentes() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let worker = world.agent_with_scope("forge", "Forge", project, ToolScope::Worker);

    let first = world.call(&argo, "firecrawl", search_args());
    let second = world.call(&worker, "firecrawl", search_args());
    let from_cli = cli_call(&world, &worker, "firecrawl", search_args());

    for outcome in [&first, &second, &from_cli] {
        assert!(outcome.is_error, "sem consentimento não pode chamar a rede: {}", outcome.text);
        assert!(outcome.text.contains("consentimento"), "{}", outcome.text);
    }
    let consents = open_consents(&world);
    assert_eq!(consents.len(), 1, "uma decisão só, mesmo com três pedidos");
    assert_eq!(consents[0].1, vec![CONSENT_ALLOW.to_string(), CONSENT_DENY.to_string()]);
    assert_eq!(consent(&world), FirecrawlConsent::Pending);
}

#[test]
fn consentimento_aparece_na_conversa_do_card_em_que_o_agente_trabalha() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let state = world.app.state::<AppState>();
    let key = crate::session_key::SessionKey { project_id: project, agent: crate::agents::Agent::argo() };
    state.flow.lock().unwrap().running.insert(key, "T1".to_string());

    world.call(&argo, "firecrawl", search_args());

    let (id, _) = open_consents(&world)[0].clone();
    assert_eq!(state.decisions.lock().unwrap()[&id].item_id.as_deref(), Some("T1"));
}

#[test]
fn agente_nao_consegue_conceder_o_proprio_consentimento() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(&argo, "firecrawl", search_args());
    let (id, _) = open_consents(&world)[0].clone();

    let by_decision = world.call(
        &argo,
        "app_command_call",
        json!({ "name": "answer_decision", "arguments": { "id": id, "answer": CONSENT_ALLOW } }),
    );
    let by_setting = world.call(
        &argo,
        "app_command_call",
        json!({ "name": "set_setting", "arguments": { "key": "firecrawl", "value": "{\"consent\":\"granted\"}" } }),
    );
    let by_ui_command = cli_call(
        &world,
        &argo,
        "save_firecrawl_settings",
        json!({ "consent": "granted" }),
    );

    assert!(by_ui_command.is_error, "o agente não pode se autorizar: {}", by_ui_command.text);
    for outcome in [&by_decision, &by_setting] {
        assert!(
            outcome.text.contains("awaiting_user_confirmation"),
            "o agente só pode pedir confirmação ao usuário: {}",
            outcome.text
        );
    }
    assert_eq!(consent(&world), FirecrawlConsent::Pending);
    assert!(
        open_consents(&world).iter().any(|(open_id, _)| *open_id == id),
        "a decisão continua esperando o usuário"
    );
}

#[test]
fn recusa_do_usuario_bloqueia_e_nada_e_entregue_as_clis() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    world.call(&argo, "firecrawl", search_args());
    let (id, _) = open_consents(&world)[0];

    answer_as_user(&world, id, CONSENT_DENY);

    assert_eq!(consent(&world), FirecrawlConsent::Declined);
    let again = world.call(&argo, "firecrawl", search_args());
    assert!(again.is_error);
    assert!(again.text.contains("recusou"), "{}", again.text);
    assert!(open_consents(&world).is_empty(), "recusa não reabre a pergunta");
    assert!(firecrawl::session_server(world.app.handle(), project).is_none());
}

#[test]
fn aceite_do_usuario_entrega_o_firecrawl_na_config_do_claude_com_ferramentas_liberadas() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    assert!(firecrawl::session_server(world.app.handle(), project).is_none());
    world.call(&argo, "firecrawl", search_args());
    let (id, _) = open_consents(&world)[0];

    answer_as_user(&world, id, CONSENT_ALLOW);

    assert_eq!(consent(&world), FirecrawlConsent::Granted);
    let server = firecrawl::session_server(world.app.handle(), project)
        .expect("com consentimento o Firecrawl vai para a sessão");
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-firecrawl-cfg-{}", std::process::id()));
    let mut session = world
        .server
        .open_session(&dir, super::support::binding("argo", "Argo"))
        .expect("sessão");
    session.attach_external(vec![server]).expect("anexar Firecrawl");

    let config = session.config().expect("config da CLI");
    let written: Value =
        serde_json::from_str(&std::fs::read_to_string(config.path()).unwrap()).unwrap();
    assert!(written["mcpServers"]["vokia"].is_object(), "o Vokia continua no arquivo");
    assert_eq!(written["mcpServers"]["firecrawl"]["type"], "http");
    assert!(config.allowed_tools().iter().any(|tool| tool == "mcp__firecrawl"));
    drop(session);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn projeto_somente_leitura_nao_sai_para_a_rede_nem_recebe_o_firecrawl() {
    let world = world();
    let project = world.project("a");
    world
        .db()
        .set_permission_level(project, PermissionLevel::Leitura)
        .unwrap();
    firecrawl::save_settings(
        world.db(),
        &firecrawl::FirecrawlSettings {
            consent: FirecrawlConsent::Granted,
            api_key: None,
        },
    )
    .unwrap();
    let argo = world.agent("argo", "Argo", project);

    let outcome = world.call(&argo, "firecrawl", scrape_args());

    assert!(outcome.is_error);
    assert!(outcome.text.contains("Somente leitura"), "{}", outcome.text);
    assert!(open_consents(&world).is_empty());
    assert!(firecrawl::session_server(world.app.handle(), project).is_none());
}

// Rede real, fora da suíte padrão: `cargo test firecrawl_live_session`.
#[test]
fn firecrawl_live_session_le_pagina_real_no_vokia_sem_consentimento() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    let scraped = world.call(&argo, "firecrawl", scrape_args());
    let from_cli = cli_call(&world, &argo, "firecrawl", scrape_args());

    for outcome in [&scraped, &from_cli] {
        assert!(!outcome.is_error, "{}", outcome.text);
        assert!(outcome.text.contains(SCRAPED_MARKER), "{}", outcome.text);
        assert!(outcome.text.contains(r#""engine":"vokia""#), "{}", outcome.text);
    }
    assert!(open_consents(&world).is_empty());
}

#[test]
fn firecrawl_live_session_le_artigo_e_pdf_reais_no_vokia() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);

    let article = world.call(&argo, "firecrawl", scrape_url_args("https://en.wikipedia.org/wiki/Rust_(programming_language)"));
    let pdf = world.call(&argo, "firecrawl", scrape_url_args("https://www.w3.org/WAI/ER/tests/xhtml/testfiles/resources/pdf/dummy.pdf"));

    assert!(!article.is_error, "{}", article.text);
    assert!(article.text.contains("title: Rust (programming language)"), "{}", &article.text[..article.text.len().min(600)]);
    assert!(article.text.contains("memory safety"), "{}", &article.text[..article.text.len().min(600)]);
    assert!(!pdf.is_error, "{}", pdf.text);
    assert!(pdf.text.contains("Dummy PDF file"), "{}", pdf.text);
}

// Com FIRECRAWL_API_KEY usa a chave; sem ela vai pelo Keyless, que a Firecrawl pode recusar por IP.
#[test]
fn firecrawl_live_session_busca_na_nuvem_depois_do_consentimento() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let api_key = std::env::var("FIRECRAWL_API_KEY").ok();
    let expected_backend = if api_key.is_some() { "api_key" } else { "keyless" };
    world.call(&argo, "firecrawl", search_args());
    let (id, _) = open_consents(&world)[0];
    answer_as_user(&world, id, CONSENT_ALLOW);
    if let Some(key) = api_key {
        let mut settings = firecrawl::load_settings(world.db());
        settings.api_key = Some(key);
        firecrawl::save_settings(world.db(), &settings).unwrap();
    }

    let searched = world.call(&argo, "firecrawl", search_args());
    let from_cli = cli_call(&world, &argo, "firecrawl", search_args());

    for outcome in [&searched, &from_cli] {
        assert!(!outcome.is_error, "{}", outcome.text);
        assert!(outcome.text.contains(r#""engine": "firecrawl""#), "{}", outcome.text);
        assert!(outcome.text.contains(expected_backend), "{}", outcome.text);
    }
}

struct ProjectFolder {
    id: i64,
    dir: std::path::PathBuf,
}

impl Drop for ProjectFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn project_with_folder(world: &World, tag: &str) -> ProjectFolder {
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-firecrawl-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let id = world
        .db()
        .insert_project(&crate::db::NewProject {
            name: tag,
            symbol: "folder",
            description: "",
            path: &dir.to_string_lossy(),
            origin_kind: "folder",
            origin_repo: None,
        })
        .unwrap()
        .id;
    ProjectFolder { id, dir }
}

fn parse_args(file_path: &str) -> Value {
    json!({ "tool": "firecrawl_parse", "arguments": { "filePath": file_path } })
}

// Pacote OOXML mínimo, montado como o Office monta: tipos, relações e as partes de conteúdo.
fn ooxml(parts: &[(&str, &str)]) -> Vec<u8> {
    use std::io::Write;
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (name, content) in parts {
        zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
        zip.write_all(content.as_bytes()).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn docx(body: &str) -> Vec<u8> {
    ooxml(&[
        ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>"#),
        ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#),
        ("word/document.xml", &format!(r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{body}</w:body></w:document>"#)),
    ])
}

fn paragraph(text: &str) -> String {
    format!("<w:p><w:r><w:t>{text}</w:t></w:r></w:p>")
}

fn word_table(rows: &[[&str; 2]]) -> String {
    let rows: String = rows
        .iter()
        .map(|cells| {
            let cells: String = cells.iter().map(|cell| format!("<w:tc>{}</w:tc>", paragraph(cell))).collect();
            format!("<w:tr>{cells}</w:tr>")
        })
        .collect();
    format!("<w:tbl>{rows}</w:tbl>")
}

fn report_docx() -> Vec<u8> {
    docx(&format!(
        "{}{}",
        paragraph("Receita do trimestre cresceu com o Vokia."),
        word_table(&[["Produto", "Preço"], ["Café Vokia", "12"]])
    ))
}

fn xlsx(rows: &[[&str; 2]]) -> Vec<u8> {
    let rows: String = rows
        .iter()
        .enumerate()
        .map(|(index, cells)| {
            let line = index + 1;
            format!(
                r#"<row r="{line}"><c r="A{line}" t="inlineStr"><is><t>{}</t></is></c><c r="B{line}" t="inlineStr"><is><t>{}</t></is></c></row>"#,
                cells[0], cells[1]
            )
        })
        .collect();
    ooxml(&[
        ("[Content_Types].xml", r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#),
        ("_rels/.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#),
        ("xl/workbook.xml", r#"<?xml version="1.0" encoding="UTF-8"?><workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Vendas" sheetId="1" r:id="rId1"/></sheets></workbook>"#),
        ("xl/_rels/workbook.xml.rels", r#"<?xml version="1.0" encoding="UTF-8"?><Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#),
        ("xl/worksheets/sheet1.xml", &format!(r#"<?xml version="1.0" encoding="UTF-8"?><worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetData>{rows}</sheetData></worksheet>"#)),
    ])
}

const ARTICLE_MARKER: &str = "O Vokia coordena agentes de IA";
const NAV_MARKER: &str = "Menu principal do site";
const FOOTER_MARKER: &str = "Todos os direitos reservados";
const SCRIPT_MARKER: &str = "trackVisitor";

fn article_page() -> String {
    let paragraphs: String = (1..=6)
        .map(|n| format!("<p>{ARTICLE_MARKER} em paralelo, parágrafo {n}, com contexto, memória e decisões do usuário registradas no projeto.</p>"))
        .collect();
    format!(
        r#"<!doctype html><html><head><title>Como o Vokia lê a web</title><script>function {SCRIPT_MARKER}() {{}}</script></head>
<body><nav><a href="/">{NAV_MARKER}</a></nav><header>Cabeçalho</header>
<main><article><h1>Como o Vokia lê a web</h1>{paragraphs}<a href="/docs">Documentação</a></article></main>
<footer>{FOOTER_MARKER}</footer></body></html>"#
    )
}

// Site HTTP real no loopback; encerrado no Drop para não sobrar servidor entre testes.
struct Site {
    base: String,
    handle: tokio::task::JoinHandle<()>,
}

impl Site {
    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.base)
    }
}

impl Drop for Site {
    fn drop(&mut self) {
        self.handle.abort();
    }
}

fn serve_site() -> Site {
    use axum::http::{header::CONTENT_TYPE, StatusCode};
    use axum::routing::get;
    fn page(status: StatusCode, content_type: &'static str, body: Vec<u8>) -> axum::routing::MethodRouter {
        get(move || {
            let body = body.clone();
            async move { (status, [(CONTENT_TYPE, content_type)], body) }
        })
    }
    let (latin1, _, _) = encoding_rs::WINDOWS_1252.encode("<html><body><h1>Promoção de verão</h1><p>Preços válidos até março.</p></body></html>");
    let router = axum::Router::new()
        .route("/artigo", page(StatusCode::OK, "text/html; charset=utf-8", article_page().into_bytes()))
        .route("/latin1", page(StatusCode::OK, "text/html; charset=iso-8859-1", latin1.into_owned()))
        .route("/relatorio", page(StatusCode::OK, "application/octet-stream", report_docx()))
        .route("/so-js", page(StatusCode::OK, "text/html", br#"<html><body><div id="root"></div><script src="/app.js"></script></body></html>"#.to_vec()))
        .route("/bloqueado", page(StatusCode::FORBIDDEN, "text/html", b"<h1>Access denied</h1>".to_vec()))
        .route("/sumiu", page(StatusCode::NOT_FOUND, "text/html", b"<h1>Not found</h1>".to_vec()))
        // Mesmo formato do example.com atual: um parágrafo curto e um script de analytics.
        .route("/curta", page(StatusCode::OK, "text/html; charset=utf-8", "<!doctype html><html><head><title>Domínio de exemplo</title></head><body><p>Este domínio serve para exemplos de documentação, sem pedir permissão.</p><script src=/s.js></script></body></html>".as_bytes().to_vec()));
    run(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", listener.local_addr().unwrap());
        let handle = tokio::spawn(async move {
            let _ = axum::serve(listener, router).await;
        });
        Site { base, handle }
    })
}

#[test]
fn scrape_le_a_pagina_no_vokia_sem_consentimento_e_sem_navegacao_scripts_ou_rodape() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();

    let scraped = world.call(&argo, "firecrawl", scrape_url_args(&site.url("/artigo")));
    let from_cli = cli_call(&world, &argo, "firecrawl", scrape_url_args(&site.url("/artigo")));

    for outcome in [&scraped, &from_cli] {
        assert!(!outcome.is_error, "{}", outcome.text);
        assert!(outcome.text.contains(r#""engine":"vokia""#), "{}", outcome.text);
        assert!(outcome.text.contains("title: Como o Vokia lê a web"), "{}", outcome.text);
        assert!(outcome.text.contains(ARTICLE_MARKER), "{}", outcome.text);
        for noise in [NAV_MARKER, FOOTER_MARKER, SCRIPT_MARKER] {
            assert!(!outcome.text.contains(noise), "{noise} vazou: {}", outcome.text);
        }
    }
    assert!(open_consents(&world).is_empty(), "leitura local não pede consentimento");
    assert_eq!(consent(&world), FirecrawlConsent::Pending);
}

#[test]
fn scrape_converte_documento_servido_pela_url_e_respeita_o_charset_da_pagina() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();

    let document = world.call(&argo, "firecrawl", scrape_url_args(&site.url("/relatorio")));
    let latin1 = world.call(&argo, "firecrawl", scrape_url_args(&site.url("/latin1")));

    assert!(!document.is_error, "{}", document.text);
    assert!(document.text.contains("Receita do trimestre"), "{}", document.text);
    assert!(document.text.contains("Café Vokia"), "{}", document.text);
    assert!(!latin1.is_error, "{}", latin1.text);
    assert!(latin1.text.contains("Promoção de verão"), "{}", latin1.text);
    assert!(latin1.text.contains("Preços válidos até março"), "{}", latin1.text);
}

#[test]
fn scrape_que_exige_navegador_pede_a_nuvem_pelo_consentimento_e_respeita_a_recusa() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();

    let javascript = world.call(&argo, "firecrawl", scrape_url_args(&site.url("/so-js")));
    let blocked = world.call(&argo, "firecrawl", scrape_url_args(&site.url("/bloqueado")));

    assert!(javascript.is_error);
    assert!(javascript.text.contains("JavaScript"), "{}", javascript.text);
    assert!(javascript.text.contains("consentimento"), "{}", javascript.text);
    assert!(blocked.is_error);
    assert!(blocked.text.contains("403"), "{}", blocked.text);
    let consents = open_consents(&world);
    assert_eq!(consents.len(), 1, "uma decisão só para os dois pedidos");

    answer_as_user(&world, consents[0].0, CONSENT_DENY);
    let after_decline = world.call(&argo, "firecrawl", scrape_url_args(&site.url("/bloqueado")));
    assert!(after_decline.is_error);
    assert!(after_decline.text.contains("403"), "{}", after_decline.text);
    assert!(after_decline.text.contains("recusou"), "{}", after_decline.text);
    assert!(open_consents(&world).is_empty(), "recusa não reabre a pergunta");
}

#[test]
fn scrape_de_pagina_inexistente_ou_esquema_nao_http_falha_sem_abrir_decisao() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();

    let missing = world.call(&argo, "firecrawl", scrape_url_args(&site.url("/sumiu")));
    let local_file = world.call(&argo, "firecrawl", scrape_url_args("file:///C:/Windows/win.ini"));
    let without_url = world.call(&argo, "firecrawl", json!({ "tool": "firecrawl_scrape", "arguments": {} }));

    assert!(missing.is_error);
    assert!(missing.text.contains("404"), "{}", missing.text);
    assert!(local_file.is_error);
    assert!(local_file.text.contains("http"), "{}", local_file.text);
    assert!(without_url.is_error);
    assert!(without_url.text.contains("url"), "{}", without_url.text);
    assert!(open_consents(&world).is_empty());
}

#[test]
fn parse_converte_word_excel_csv_e_html_do_projeto_no_vokia_sem_consentimento() {
    let world = world();
    let project = project_with_folder(&world, "parse-local");
    let argo = world.agent("argo", "Argo", project.id);
    std::fs::create_dir_all(project.dir.join("docs")).unwrap();
    std::fs::write(project.dir.join("docs/relatorio.docx"), report_docx()).unwrap();
    std::fs::write(project.dir.join("vendas.xlsx"), xlsx(&[["Mês", "Total"], ["Março", "4200"]])).unwrap();
    std::fs::write(project.dir.join("precos.csv"), "produto,preco\nCafe Vokia,12\n").unwrap();
    std::fs::write(project.dir.join("pagina.html"), article_page()).unwrap();

    let word = world.call(&argo, "firecrawl", parse_args("docs/relatorio.docx"));
    let excel = cli_call(&world, &argo, "firecrawl", parse_args("vendas.xlsx"));
    let csv = world.call(&argo, "firecrawl", parse_args("precos.csv"));
    let html = world.call(&argo, "firecrawl", parse_args(&project.dir.join("pagina.html").to_string_lossy()));

    for (outcome, markers) in [
        (&word, vec!["Receita do trimestre", "| Café Vokia | 12 |"]),
        (&excel, vec!["| Mês | Total |", "| Março | 4200 |"]),
        (&csv, vec!["Cafe Vokia", "|"]),
        (&html, vec![ARTICLE_MARKER]),
    ] {
        assert!(!outcome.is_error, "{}", outcome.text);
        assert!(outcome.text.contains(r#""engine":"vokia""#), "{}", outcome.text);
        for marker in markers {
            assert!(outcome.text.contains(marker), "faltou {marker}: {}", outcome.text);
        }
    }
    assert!(!html.text.contains(SCRIPT_MARKER), "{}", html.text);
    assert!(!word.text.contains(r"\\?"), "caminho sem prefixo verbatim do Windows: {}", word.text);
    assert!(open_consents(&world).is_empty());
}

#[test]
fn parse_funciona_em_projeto_somente_leitura_mas_scrape_continua_bloqueado() {
    let world = world();
    let project = project_with_folder(&world, "parse-leitura");
    world
        .db()
        .set_permission_level(project.id, PermissionLevel::Leitura)
        .unwrap();
    let argo = world.agent("argo", "Argo", project.id);
    std::fs::write(project.dir.join("precos.csv"), "produto,preco\nCafe Vokia,12\n").unwrap();
    let site = serve_site();

    let parsed = world.call(&argo, "firecrawl", parse_args("precos.csv"));
    let scraped = world.call(&argo, "firecrawl", scrape_url_args(&site.url("/artigo")));

    assert!(!parsed.is_error, "ler arquivo do projeto não sai para a rede: {}", parsed.text);
    assert!(parsed.text.contains("Cafe Vokia"), "{}", parsed.text);
    assert!(scraped.is_error);
    assert!(scraped.text.contains("Somente leitura"), "{}", scraped.text);
}

#[test]
fn parse_de_documento_corrompido_falha_com_erro_claro_e_sem_pedir_a_nuvem() {
    let world = world();
    let project = project_with_folder(&world, "parse-corrompido");
    let argo = world.agent("argo", "Argo", project.id);
    std::fs::write(project.dir.join("quebrado.docx"), b"isto nao e um docx").unwrap();

    let outcome = world.call(&argo, "firecrawl", parse_args("quebrado.docx"));

    assert!(outcome.is_error);
    assert!(outcome.text.contains("converter o documento"), "{}", outcome.text);
    assert!(open_consents(&world).is_empty());
}

#[test]
fn parse_recusa_arquivo_fora_do_projeto() {
    let world = world();
    let project = project_with_folder(&world, "parse-fora");
    let argo = world.agent("argo", "Argo", project.id);
    let outside_dir = crate::test_dirs::temp_dir().join(format!("vokia-firecrawl-segredo-{}", std::process::id()));
    std::fs::create_dir_all(&outside_dir).unwrap();
    let secret = outside_dir.join("segredo.csv");
    std::fs::write(&secret, "chave,valor\n").unwrap();
    let traversal = format!("../{}/segredo.csv", outside_dir.file_name().unwrap().to_string_lossy());

    let absolute = world.call(&argo, "firecrawl", parse_args(&secret.to_string_lossy()));
    let relative = world.call(&argo, "firecrawl", parse_args(&traversal));

    for outcome in [&absolute, &relative] {
        assert!(outcome.is_error, "arquivo fora do projeto não pode ser lido: {}", outcome.text);
        assert!(outcome.text.contains("pasta do projeto"), "{}", outcome.text);
        assert!(!outcome.text.contains("chave,valor"), "{}", outcome.text);
    }
    let _ = std::fs::remove_dir_all(outside_dir);
}

#[test]
fn parse_recusa_formato_nao_suportado_e_arquivo_inexistente() {
    let world = world();
    let project = project_with_folder(&world, "parse-formato");
    let argo = world.agent("argo", "Argo", project.id);
    std::fs::write(project.dir.join("script.sh"), "echo oi\n").unwrap();

    let unsupported = world.call(&argo, "firecrawl", parse_args("script.sh"));
    let missing = world.call(&argo, "firecrawl", parse_args("nao-existe.pdf"));

    assert!(unsupported.is_error);
    assert!(unsupported.text.contains("Formato não suportado"), "{}", unsupported.text);
    assert!(missing.is_error);
    assert!(missing.text.contains("Arquivo não encontrado"), "{}", missing.text);
}

#[test]
fn scrape_de_pagina_curta_com_script_nao_e_confundida_com_pagina_que_exige_javascript() {
    let world = world();
    let project = world.project("a");
    let argo = world.agent("argo", "Argo", project);
    let site = serve_site();

    let outcome = world.call(&argo, "firecrawl", scrape_url_args(&site.url("/curta")));

    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("title: Domínio de exemplo"), "{}", outcome.text);
    assert!(outcome.text.contains("Este domínio serve para exemplos"), "{}", outcome.text);
    assert!(open_consents(&world).is_empty());
}
