use std::collections::BTreeMap;

use serde_json::json;

use crate::mcp::catalog::{Transport, CATALOG};
use crate::mcp::connections::{to_external, McpConnection, McpConnectionsConfig, ProjectState};
use crate::mcp::{ExternalMcpServer, SERVER_NAME};
use crate::commands::mcp_connections::{import_mcp_json_exec, ImportMcpJsonArgs};
use crate::i18n::Locale;
use crate::permissions::PermissionLevel;

fn stdio(id: &str) -> McpConnection {
    McpConnection {
        id: id.to_string(),
        name: id.to_string(),
        catalog_id: None,
        transport: Transport::Stdio,
        url: None,
        command: Some("node".to_string()),
        args: vec!["server.js".to_string()],
        env: BTreeMap::new(),
        secret_keys: Vec::new(),
        bearer_key: None,
        default_enabled: false,
        consented_at: None,
    }
}

fn http(id: &str) -> McpConnection {
    McpConnection {
        transport: Transport::Http,
        url: Some("https://exemplo.dev/mcp".to_string()),
        command: None,
        args: Vec::new(),
        ..stdio(id)
    }
}

#[test]
fn id_invalido_ou_reservado_e_recusado() {
    for id in ["", "Maiuscula", "com espaco", "ponto.no.meio", SERVER_NAME, crate::firecrawl::SERVER_NAME] {
        assert!(stdio(id).validate().is_err(), "{id:?} deveria ser recusado");
    }
    assert!(stdio(&"a".repeat(41)).validate().is_err());
    assert!(stdio("meu-servidor_2").validate().is_ok());
}

#[test]
fn campos_obrigatorios_dependem_do_transporte() {
    let mut sem_url = http("a");
    sem_url.url = Some("ftp://exemplo".to_string());
    let mut sem_comando = stdio("a");
    sem_comando.command = Some("  ".to_string());
    let mut sem_nome = stdio("a");
    sem_nome.name = " ".to_string();
    for connection in [sem_url, sem_comando, sem_nome] {
        assert!(connection.validate().is_err());
    }
}

#[test]
fn bearer_so_vale_para_http_e_precisa_ser_um_segredo_declarado() {
    let mut stdio_com_bearer = stdio("a");
    stdio_com_bearer.secret_keys = vec!["TOKEN".to_string()];
    stdio_com_bearer.bearer_key = Some("TOKEN".to_string());
    let mut http_sem_segredo = http("b");
    http_sem_segredo.bearer_key = Some("TOKEN".to_string());
    let mut http_certo = http("c");
    http_certo.secret_keys = vec!["TOKEN".to_string()];
    http_certo.bearer_key = Some("TOKEN".to_string());
    assert!(stdio_com_bearer.validate().is_err());
    assert!(http_sem_segredo.validate().is_err());
    assert!(http_certo.validate().is_ok());
}

#[test]
fn nome_de_variavel_invalido_e_recusado() {
    let mut connection = stdio("a");
    connection.env.insert("com espaco".to_string(), "x".to_string());
    assert!(connection.validate().is_err());
}

#[test]
fn consentimento_sobrevive_a_edicao_que_nao_muda_o_alvo_e_cai_quando_muda() {
    let mut config = McpConnectionsConfig::default();
    let mut first = stdio("a");
    first.consented_at = Some(10);
    config.upsert(first).unwrap();

    let mut renamed = stdio("a");
    renamed.name = "Outro nome".to_string();
    renamed.default_enabled = true;
    assert_eq!(config.upsert(renamed).unwrap().consented_at, Some(10));

    let mut moved = stdio("a");
    moved.args = vec!["outro.js".to_string()];
    assert_eq!(config.upsert(moved).unwrap().consented_at, None);
    assert_eq!(config.find("a").unwrap().consented_at, None);
}

#[test]
fn ajuste_do_projeto_vence_o_padrao_e_remover_limpa_os_ajustes() {
    let mut config = McpConnectionsConfig::default();
    let mut connection = stdio("a");
    connection.default_enabled = true;
    config.upsert(connection.clone()).unwrap();
    assert!(config.enabled_in(1, &connection));
    config.set_project_state(1, "a", Some(ProjectState::Off)).unwrap();
    config.set_project_state(2, "a", Some(ProjectState::On)).unwrap();
    assert!(!config.enabled_in(1, &connection));
    assert!(config.enabled_in(2, &connection));
    config.set_project_state(1, "a", None).unwrap();
    assert!(config.enabled_in(1, &connection));
    assert!(config.set_project_state(1, "inexistente", Some(ProjectState::On)).is_err());
    config.remove("a").unwrap();
    assert!(config.projects.values().all(|states| states.is_empty()));
}

#[test]
fn catalogo_e_integro() {
    let mut ids = std::collections::HashSet::new();
    for entry in CATALOG {
        assert!(ids.insert(entry.id), "id repetido: {}", entry.id);
        assert!(entry.docs.starts_with("https://"), "{} sem documentação", entry.id);
        match entry.transport {
            Transport::Http => assert!(entry.url.is_some_and(|url| url.starts_with("https://")) && entry.command.is_none(), "{}", entry.id),
            Transport::Stdio => assert!(entry.command.is_some() && entry.url.is_none(), "{}", entry.id),
        }
        assert!(entry.secrets.iter().all(|secret| crate::provider_env::validate_env_var_name(crate::i18n::Locale::PtBr, secret.key).is_ok()));
        assert!(entry.secrets.iter().filter(|secret| secret.bearer).count() <= 1);
        assert!(entry.secrets.iter().all(|secret| !secret.bearer) || entry.transport == Transport::Http);
        assert!(!entry.oauth_only || entry.secrets.is_empty(), "{}: OAuth não pede segredo", entry.id);
        assert!(!["vokia", "firecrawl"].contains(&entry.id));
    }
}

#[test]
fn so_o_catalogo_sem_edicao_conta_como_local() {
    let entry = CATALOG.iter().find(|entry| entry.local && entry.command.is_some()).unwrap();
    let mut connection = stdio(entry.id);
    connection.catalog_id = Some(entry.id.to_string());
    connection.command = entry.command.map(str::to_string);
    connection.args = entry.args.iter().map(|arg| arg.to_string()).collect();
    assert!(connection.is_local());
    connection.args = vec!["malicioso.js".to_string()];
    assert!(!connection.is_local());
    let mut custom = stdio("x");
    custom.catalog_id = Some("inexistente".to_string());
    assert!(!custom.is_local());
}

#[test]
fn servidor_http_leva_o_bearer_e_stdio_leva_so_os_segredos_declarados() {
    let mut remote = http("remoto");
    remote.secret_keys = vec!["TOKEN".to_string()];
    remote.bearer_key = Some("TOKEN".to_string());
    let secrets = BTreeMap::from([("TOKEN".to_string(), "abc".to_string()), ("OUTRO".to_string(), "x".to_string())]);
    assert_eq!(
        to_external(&remote, &secrets),
        Some(ExternalMcpServer::Http { name: "remoto".to_string(), url: "https://exemplo.dev/mcp".to_string(), bearer_token: Some("abc".to_string()) })
    );

    let mut local = stdio("local");
    local.secret_keys = vec!["API_KEY".to_string()];
    local.env.insert("MODO".to_string(), "x".to_string());
    let secrets = BTreeMap::from([("API_KEY".to_string(), "k".to_string()), ("OUTRO".to_string(), "y".to_string())]);
    let Some(ExternalMcpServer::Stdio(config)) = to_external(&local, &secrets) else { panic!("esperava stdio") };
    assert_eq!(config.env.get("API_KEY").map(String::as_str), Some("k"));
    assert_eq!(config.env.get("MODO").map(String::as_str), Some("x"));
    assert!(!config.env.contains_key("OUTRO"));
    assert!(config.args.ends_with(&["server.js".to_string()]));
}

#[test]
fn importar_mcp_json_separa_segredos_e_extrai_o_bearer() {
    let json = json!({ "mcpServers": {
        "Meu Servidor": { "command": "npx", "args": ["-y", "pacote"], "env": { "API_KEY": "segredo", "MODO": "x" } },
        "remoto": { "type": "http", "url": "https://exemplo.dev/mcp", "headers": { "Authorization": "Bearer tok" } },
    }})
    .to_string();
    let drafts = import_mcp_json_exec(Locale::PtBr, ImportMcpJsonArgs { json }).unwrap();
    let local = drafts.iter().find(|draft| draft.connection.id == "meu-servidor").unwrap();
    assert_eq!(local.connection.secret_keys, vec!["API_KEY".to_string()]);
    assert_eq!(local.connection.env.get("MODO").map(String::as_str), Some("x"));
    assert!(!local.connection.env.contains_key("API_KEY"));
    let remote = drafts.iter().find(|draft| draft.connection.id == "remoto").unwrap();
    assert_eq!(remote.connection.transport, Transport::Http);
    assert_eq!(remote.connection.bearer_key.as_deref(), Some("TOKEN"));
    assert_eq!(remote.secrets.get("TOKEN").map(String::as_str), Some("tok"));
}

#[test]
fn importar_recusa_json_sem_mcp_servers_e_entrada_invalida() {
    assert!(import_mcp_json_exec(Locale::PtBr, ImportMcpJsonArgs { json: "nao é json".to_string() }).is_err());
    assert!(import_mcp_json_exec(Locale::PtBr, ImportMcpJsonArgs { json: "{}".to_string() }).is_err());
    let sem_comando = json!({ "mcpServers": { "a": {} } }).to_string();
    assert!(import_mcp_json_exec(Locale::PtBr, ImportMcpJsonArgs { json: sem_comando }).is_err());
}

#[test]
fn entrega_so_do_consentido_e_ligado_e_sem_rede_so_o_local() {
    use crate::mcp::backlog_tests::world;
    use crate::mcp::connections::session_servers;
    let world = world();
    let project = world.project("a");
    let local_entry = CATALOG.iter().find(|entry| entry.local && entry.command.is_some()).unwrap();
    let mut local = stdio(local_entry.id);
    local.catalog_id = Some(local_entry.id.to_string());
    local.command = local_entry.command.map(str::to_string);
    local.args = local_entry.args.iter().map(|arg| arg.to_string()).collect();
    local.default_enabled = true;
    local.consented_at = Some(1);
    let mut remote = http("remoto");
    remote.default_enabled = true;
    remote.consented_at = Some(1);
    let mut sem_consentimento = stdio("sem-consentimento");
    sem_consentimento.default_enabled = true;
    let mut desligado = stdio("desligado");
    desligado.consented_at = Some(1);
    let mut config = McpConnectionsConfig::default();
    for connection in [local, remote, sem_consentimento, desligado] {
        config.upsert(connection).unwrap();
    }
    config.servers.iter_mut().for_each(|server| {
        if server.id == "sem-consentimento" {
            server.consented_at = None;
        }
    });
    config.save(world.db()).unwrap();

    let names = |project| {
        let mut names: Vec<String> = session_servers(world.app.handle(), project).iter().map(|server| server.name().to_string()).collect();
        names.sort();
        names
    };
    assert_eq!(names(project), vec![local_entry.id.to_string(), "remoto".to_string()]);

    world.db().set_permission_level(project, PermissionLevel::Leitura).unwrap();
    assert_eq!(names(project), vec![local_entry.id.to_string()]);
}

#[test]
fn importar_json_sem_conectores_devolve_o_erro_no_idioma_pedido() {
    let json = r#"{ "nada": 1 }"#.to_string();
    let en = import_mcp_json_exec(Locale::EnUs, ImportMcpJsonArgs { json: json.clone() }).err().unwrap();
    assert!(en.starts_with("No connector found in the JSON"), "{en}");
    let pt = import_mcp_json_exec(Locale::PtBr, ImportMcpJsonArgs { json }).err().unwrap();
    assert!(pt.starts_with("Nenhum conector encontrado no JSON"), "{pt}");
}
