use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::card_workspace_tests::{commit, git_in, scenario, Scenario, SHARED_FILE};
use crate::commands::issue_sync::{save_linear_api_key_exec, schedule_issue_close, SaveLinearApiKeyArgs};
use crate::provider_env::ProviderEnvRegistry;
use tauri::Manager;

const GITHUB_ISSUE_URL: &str = "https://github.com/acme/app/issues/12";
const LINEAR_ISSUE_URL: &str = "https://linear.app/acme/issue/ENG-7/corrigir-cadastro";
const WAIT_LIMIT: Duration = Duration::from_secs(10);

const GH_LIST: &str = r#"[{"number":12,"title":"Corrigir login","url":"https://github.com/acme/app/issues/12","state":"OPEN","labels":[{"name":"bug"}],"author":{"login":"ana"},"body":"Falha ao logar"}]"#;

const LINEAR_LIST: &str = r#"{"data":{"issues":{"nodes":[{"identifier":"ENG-7","title":"Corrigir cadastro","url":"https://linear.app/acme/issue/ENG-7/corrigir-cadastro","description":"Falha no cadastro","state":{"name":"Todo","type":"unstarted"},"labels":{"nodes":[{"name":"bug"}]},"creator":{"name":"Ana"}}]}}}"#;
const LINEAR_ISSUE: &str = r#"{"data":{"issue":{"id":"uuid-7","state":{"type":"started"},"team":{"states":{"nodes":[{"id":"state-late","type":"completed","position":2},{"id":"state-done","type":"completed","position":1},{"id":"state-todo","type":"unstarted","position":0}]}}}}}"#;
const LINEAR_MUTATION: &str = r#"{"data":{"ok":{"success":true}}}"#;

// gh falso no PATH: devolve JSON fixo e registra cada chamada, para provar o que o app pediu ao GitHub.
struct FakeGh {
    dir: PathBuf,
    original_path: Option<std::ffi::OsString>,
}

impl FakeGh {
    fn install(issue_state: &str) -> FakeGh {
        let dir = crate::test_dirs::temp_dir().join(format!("vokia-fake-gh-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("list.json"), GH_LIST).unwrap();
        fs::write(dir.join("view.json"), format!(r#"{{"state":"{issue_state}"}}"#)).unwrap();
        let _ = fs::remove_file(dir.join("calls.log"));
        Self::write_script(&dir);
        let original_path = std::env::var_os("PATH");
        let mut paths = vec![dir.clone()];
        paths.extend(std::env::split_paths(&original_path.clone().unwrap_or_default()));
        std::env::set_var("PATH", std::env::join_paths(paths).unwrap());
        FakeGh { dir, original_path }
    }

    #[cfg(windows)]
    fn write_script(dir: &std::path::Path) {
        let script = "@echo off\r\necho %* >>\"%~dp0calls.log\"\r\n\
            if \"%1 %2\"==\"issue list\" (type \"%~dp0list.json\" & exit /b 0)\r\n\
            if \"%1 %2\"==\"issue view\" (type \"%~dp0view.json\" & exit /b 0)\r\nexit /b 0\r\n";
        fs::write(dir.join("gh.cmd"), script).unwrap();
    }

    #[cfg(unix)]
    fn write_script(dir: &std::path::Path) {
        use std::os::unix::fs::PermissionsExt;
        let script = "#!/bin/sh\necho \"$@\" >> \"$(dirname \"$0\")/calls.log\"\n\
            case \"$1 $2\" in\n\"issue list\") cat \"$(dirname \"$0\")/list.json\";;\n\
            \"issue view\") cat \"$(dirname \"$0\")/view.json\";;\nesac\n";
        let path = dir.join("gh");
        fs::write(&path, script).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }

    fn calls(&self) -> String {
        // O cmd grava o comentário na página de código do console, que não é UTF-8.
        String::from_utf8_lossy(&fs::read(self.dir.join("calls.log")).unwrap_or_default()).into_owned()
    }
}

impl Drop for FakeGh {
    fn drop(&mut self) {
        match &self.original_path {
            Some(path) => std::env::set_var("PATH", path),
            None => std::env::remove_var("PATH"),
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

// Servidor HTTP mínimo no lugar da API do Linear; guarda os corpos recebidos.
struct FakeLinear {
    requests: Arc<Mutex<Vec<String>>>,
}

impl FakeLinear {
    fn start() -> FakeLinear {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&requests);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                Self::serve(stream, &seen);
            }
        });
        std::env::set_var("VOKIA_LINEAR_API_URL", format!("http://127.0.0.1:{port}/graphql"));
        std::env::set_var("LINEAR_API_KEY", "lin_api_teste");
        FakeLinear { requests }
    }

    fn serve(mut stream: std::net::TcpStream, seen: &Mutex<Vec<String>>) {
        let mut raw = Vec::new();
        let mut buffer = [0u8; 4096];
        let body = loop {
            let read = stream.read(&mut buffer).unwrap_or(0);
            raw.extend_from_slice(&buffer[..read]);
            let text = String::from_utf8_lossy(&raw).to_string();
            if let Some((head, body)) = text.split_once("\r\n\r\n") {
                let length = head
                    .lines()
                    .find_map(|line| line.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                    .unwrap_or(0);
                if body.len() >= length || read == 0 {
                    break body.to_string();
                }
            } else if read == 0 {
                break String::new();
            }
        };
        let reply = if body.contains("issues(first") {
            LINEAR_LIST
        } else if body.contains("issue(id") {
            LINEAR_ISSUE
        } else {
            LINEAR_MUTATION
        };
        seen.lock().unwrap().push(body);
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}",
            reply.len()
        );
        let _ = stream.write_all(response.as_bytes());
    }

    fn bodies(&self) -> Vec<String> {
        self.requests.lock().unwrap().clone()
    }
}

impl Drop for FakeLinear {
    fn drop(&mut self) {
        std::env::remove_var("VOKIA_LINEAR_API_URL");
        std::env::remove_var("LINEAR_API_KEY");
    }
}

fn set_settings(scenario: &Scenario, settings: Value) -> Result<Value, String> {
    let mut arguments = settings;
    arguments["projectId"] = json!(scenario.project_id);
    scenario.call("set_project_card_settings", arguments)
}

fn import(scenario: &Scenario, issues: Value) -> Value {
    scenario
        .call("import_tracker_issues", json!({ "projectId": scenario.project_id, "issues": issues }))
        .expect("importação")
}

fn card(scenario: &Scenario, id: &str) -> Value {
    let backlog = scenario
        .call("list_backlog", json!({ "projectId": scenario.project_id }))
        .expect("backlog");
    backlog["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == id)
        .cloned()
        .expect("card existe")
}

fn wait_for_activity(scenario: &Scenario, id: &str, needle: &str) -> String {
    let start = Instant::now();
    loop {
        let activity = card(scenario, id)["activity"].to_string();
        if activity.contains(needle) || start.elapsed() > WAIT_LIMIT {
            return activity;
        }
        thread::sleep(Duration::from_millis(100));
    }
}

fn finish_card(scenario: &Scenario, id: &str) {
    scenario
        .world
        .db()
        .close_card(scenario.project_id, id, "usuario")
        .expect("card concluído");
    schedule_issue_close(scenario.world.app.handle(), scenario.project_id, id);
}

fn github_issue() -> Value {
    json!({ "provider": "github", "key": "12", "title": "Corrigir login", "url": GITHUB_ISSUE_URL, "body": "Falha ao logar" })
}

#[test]
fn configuracoes_do_projeto_gravam_normalizam_e_recusam_valores_invalidos() {
    let scenario = scenario();
    let initial = scenario
        .call("get_project_card_settings", json!({ "projectId": scenario.project_id }))
        .expect("leitura");
    assert_eq!(initial["closeIssuesOnDone"], false);
    assert!(initial["defaultWorkspaceMode"].is_null());
    assert_eq!(initial["linearKeyEnv"], "LINEAR_API_KEY");

    let saved = set_settings(
        &scenario,
        json!({ "defaultWorkspaceMode": "worktree", "defaultBaseRef": " main ", "closeIssuesOnDone": true, "linearTeamKey": "eng" }),
    )
    .expect("gravação");
    assert_eq!(saved["defaultBaseRef"], "main");
    assert_eq!(saved["linearTeamKey"], "ENG");
    let again = scenario
        .call("get_project_card_settings", json!({ "projectId": scenario.project_id }))
        .expect("leitura");
    assert_eq!(again["defaultWorkspaceMode"], "worktree");
    assert_eq!(again["closeIssuesOnDone"], true);

    for invalid in [
        json!({ "defaultWorkspaceMode": "sempre" }),
        json!({ "defaultBaseRef": "--upload-pack=x" }),
        json!({ "linearTeamKey": "time com espaço" }),
    ] {
        assert!(set_settings(&scenario, invalid.clone()).is_err(), "{invalid}");
    }
    let unchanged = scenario
        .call("get_project_card_settings", json!({ "projectId": scenario.project_id }))
        .expect("leitura");
    assert_eq!(unchanged["defaultBaseRef"], "main", "valor inválido não pode sobrescrever");
}

#[test]
fn base_padrao_do_projeto_origina_o_worktree_e_card_existente_recebe_ambiente_depois() {
    let scenario = scenario();
    git_in(&scenario.repo.path, &["checkout", "-b", "release"]);
    fs::write(scenario.repo.path.join(SHARED_FILE), "da release\n").unwrap();
    commit(&scenario.repo.path, "release");
    git_in(&scenario.repo.path, &["checkout", "main"]);
    set_settings(&scenario, json!({ "defaultBaseRef": "release" })).expect("base padrão");

    let from_default = scenario
        .create("Card com base padrão", json!({ "mode": "worktree" }))
        .expect("card");
    let path = PathBuf::from(from_default["worktreePath"].as_str().unwrap());
    assert_eq!(fs::read_to_string(path.join(SHARED_FILE)).unwrap(), "da release\n");

    let explicit = scenario
        .create("Card com base explícita", json!({ "mode": "worktree", "baseRef": "main" }))
        .expect("card");
    let explicit_path = PathBuf::from(explicit["worktreePath"].as_str().unwrap());
    assert_eq!(fs::read_to_string(explicit_path.join(SHARED_FILE)).unwrap(), "original\n");

    let plain = scenario
        .call(
            "create_backlog_item",
            json!({ "projectId": scenario.project_id, "request": { "title": "Card sem ambiente", "origin": "usuario" } }),
        )
        .expect("card sem ambiente");
    let prepared = scenario
        .call(
            "prepare_item_workspace",
            json!({ "projectId": scenario.project_id, "itemId": plain["id"], "workspace": { "mode": "worktree", "branch": "feat/depois" } }),
        )
        .expect("ambiente preparado");
    assert_eq!(prepared["branch"], "feat/depois");
    let prepared_path = PathBuf::from(prepared["worktreePath"].as_str().unwrap());
    assert_eq!(fs::read_to_string(prepared_path.join(SHARED_FILE)).unwrap(), "da release\n");

    let twice = scenario.call(
        "prepare_item_workspace",
        json!({ "projectId": scenario.project_id, "itemId": plain["id"], "workspace": { "mode": "worktree" } }),
    );
    assert!(twice.expect_err("já tem worktree").contains(plain["id"].as_str().unwrap()));
    let invalid = scenario.call(
        "prepare_item_workspace",
        json!({ "projectId": scenario.project_id, "itemId": "nao-existe", "workspace": { "mode": "worktree" } }),
    );
    assert!(invalid.is_err());
}

#[test]
fn issues_do_github_aparecem_na_lista_e_viram_cards_sem_duplicar() {
    let scenario = scenario();
    let gh = FakeGh::install("OPEN");
    let listed = scenario
        .call("list_tracker_issues", json!({ "projectId": scenario.project_id, "provider": "github" }))
        .expect("lista");
    assert_eq!(listed[0]["key"], "12");
    assert_eq!(listed[0]["provider"], "github");
    assert!(listed[0]["cardId"].is_null());
    assert!(gh.calls().contains("issue list"), "{}", gh.calls());

    let report = import(&scenario, json!([github_issue(), { "provider": "github", "key": "99", "title": "Sem link", "url": "https://exemplo.com/99" }]));
    assert_eq!(report["created"][0]["key"], "12");
    assert_eq!(report["failed"][0]["key"], "99");
    let created = card(&scenario, report["created"][0]["itemId"].as_str().unwrap());
    assert_eq!(created["title"], "Corrigir login");
    assert_eq!(created["description"], "Falha ao logar");
    assert_eq!(created["links"][0]["id"], "issue:12");
    assert_eq!(created["links"][0]["url"], GITHUB_ISSUE_URL);

    let repeated = import(&scenario, json!([github_issue()]));
    assert_eq!(repeated["skipped"], json!(["12"]));
    assert_eq!(repeated["created"], json!([]));
    let relisted = scenario
        .call("list_tracker_issues", json!({ "projectId": scenario.project_id, "provider": "github" }))
        .expect("lista");
    assert_eq!(relisted[0]["cardId"], created["id"]);
    assert_eq!(scenario.card_titles().len(), 1);
}

#[test]
fn card_concluido_comenta_e_fecha_a_issue_so_se_o_projeto_permitir() {
    let scenario = scenario();
    let gh = FakeGh::install("OPEN");
    let report = import(&scenario, json!([github_issue()]));
    let id = report["created"][0]["itemId"].as_str().unwrap().to_string();

    finish_card(&scenario, &id);
    thread::sleep(Duration::from_millis(500));
    assert!(!gh.calls().contains("issue close"), "sem permissão a issue não é tocada: {}", gh.calls());

    set_settings(&scenario, json!({ "closeIssuesOnDone": true })).expect("permissão");
    finish_card(&scenario, &id);
    let activity = wait_for_activity(&scenario, &id, "fechada");
    assert!(activity.contains("fechada") || activity.contains("closed"), "{activity}");
    let calls = gh.calls();
    assert!(calls.contains(&format!("issue comment {GITHUB_ISSUE_URL}")), "{calls}");
    assert!(calls.contains(&format!("issue close {GITHUB_ISSUE_URL}")), "{calls}");
    assert!(calls.contains(&id), "o comentário cita o card: {calls}");
}

#[test]
fn issue_ja_fechada_pelo_merge_nao_recebe_comentario_nem_novo_fechamento() {
    let scenario = scenario();
    let gh = FakeGh::install("CLOSED");
    set_settings(&scenario, json!({ "closeIssuesOnDone": true })).expect("permissão");
    let report = import(&scenario, json!([github_issue()]));
    let id = report["created"][0]["itemId"].as_str().unwrap().to_string();
    finish_card(&scenario, &id);
    wait_for_activity(&scenario, &id, "já estava fechada");
    let calls = gh.calls();
    assert!(calls.contains("issue view"), "{calls}");
    assert!(!calls.contains("issue close") && !calls.contains("issue comment"), "{calls}");
}

#[test]
fn issues_do_linear_sao_listadas_com_o_time_e_concluidas_no_primeiro_estado_de_conclusao() {
    let scenario = scenario();
    let linear = FakeLinear::start();
    set_settings(&scenario, json!({ "linearTeamKey": "eng", "closeIssuesOnDone": true })).expect("config");

    let listed = scenario
        .call(
            "list_tracker_issues",
            json!({ "projectId": scenario.project_id, "provider": "linear", "search": "cadastro" }),
        )
        .expect("lista do Linear");
    assert_eq!(listed[0]["key"], "ENG-7");
    assert_eq!(listed[0]["labels"], json!(["bug"]));
    let sent = linear.bodies().join("\n");
    assert!(sent.contains("\"eqIgnoreCase\":\"ENG\""), "{sent}");
    assert!(sent.contains("cadastro"), "{sent}");

    let report = import(&scenario, json!([listed[0].clone()]));
    let id = report["created"][0]["itemId"].as_str().unwrap().to_string();
    let created = card(&scenario, &id);
    assert_eq!(created["links"][0]["id"], "issue:ENG-7");
    assert_eq!(created["links"][0]["url"], LINEAR_ISSUE_URL);

    finish_card(&scenario, &id);
    wait_for_activity(&scenario, &id, "ENG-7");
    let bodies = linear.bodies().join("\n");
    assert!(bodies.contains("commentCreate"), "{bodies}");
    assert!(bodies.contains("\"stateId\":\"state-done\""), "menor posição entre os completed: {bodies}");
}

#[test]
fn chave_do_linear_guardada_no_cofre_libera_a_listagem_sem_variavel_de_ambiente() {
    let scenario = scenario();
    scenario.world.app.manage(ProviderEnvRegistry::in_memory());
    let linear = FakeLinear::start();
    std::env::remove_var("LINEAR_API_KEY");
    let status = |scenario: &Scenario| {
        scenario
            .call("get_project_card_settings", json!({ "projectId": scenario.project_id }))
            .expect("leitura")["linearKeyConfigured"]
            .clone()
    };
    assert_eq!(status(&scenario), json!(false));

    let handle = scenario.world.app.handle();
    let saved = save_linear_api_key_exec(handle, SaveLinearApiKeyArgs { api_key: "  lin_api_cofre ".into() });
    assert_eq!(saved, Ok(true));
    assert_eq!(status(&scenario), json!(true));
    let listed = scenario
        .call("list_tracker_issues", json!({ "projectId": scenario.project_id, "provider": "linear" }))
        .expect("listagem com a chave do cofre");
    assert_eq!(listed[0]["key"], "ENG-7");
    assert!(!linear.bodies().is_empty());

    let removed = save_linear_api_key_exec(handle, SaveLinearApiKeyArgs { api_key: " ".into() });
    assert_eq!(removed, Ok(false));
    assert_eq!(status(&scenario), json!(false));
}

#[test]
fn salvar_chave_do_linear_e_exclusivo_da_interface() {
    let scenario = scenario();
    let error = scenario
        .call("save_linear_api_key", json!({ "apiKey": "lin_api_agente" }))
        .expect_err("comando só da interface");
    assert!(!error.is_empty());
}

#[test]
fn linear_sem_chave_explica_qual_variavel_definir() {
    let scenario = scenario();
    std::env::remove_var("LINEAR_API_KEY");
    let error = scenario
        .call("list_tracker_issues", json!({ "projectId": scenario.project_id, "provider": "linear" }))
        .expect_err("sem chave");
    assert!(error.contains("LINEAR_API_KEY"), "{error}");
    let wrong = scenario.call("list_tracker_issues", json!({ "projectId": scenario.project_id, "provider": "jira" }));
    assert!(wrong.expect_err("provedor inválido").contains("jira"));
}
