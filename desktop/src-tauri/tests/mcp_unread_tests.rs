use std::collections::VecDeque;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use crate::agents::Agent;
use crate::commands::dispatcher::dispatch;
use crate::db::{ConversationKind, NewProject, StoredTaskResult};
use crate::events::Speaker;
use crate::session_key::SessionKey;
use crate::state::AppState;

static NEXT_REPO: AtomicU32 = AtomicU32::new(0);

const GENERAL: &str = "0";

// Falhas que os testes cobrem: contagem vazando para outro projeto, mensagem do usuário contando como novidade,
// mensagem de card contando também no canal, leitura que volta no tempo, agente marcando como lido no lugar do usuário,
// histórico antigo aparecendo como novidade depois da atualização e branch trocada embaixo de um agente em execução.

fn say(world: &World, project: i64, from: Speaker, time: u64, channel: Option<i64>, item: Option<&str>) {
    let to = if from == Speaker::User { Speaker::from(Agent::argo()) } else { Speaker::User };
    world
        .db()
        .insert_message(project, from, to, "texto", time, channel, item, None, None, None)
        .expect("mensagem de teste");
}

fn argo_says(world: &World, project: i64, time: u64, channel: Option<i64>, item: Option<&str>) {
    say(world, project, Speaker::from(Agent::argo()), time, channel, item);
}

fn channel(world: &World, project: i64, name: &str) -> i64 {
    let members = ["argo".to_string(), "lumen".to_string()];
    world.db().create_channel(project, name, &members).expect("canal de teste").id
}

fn query(world: &World, caller: &Caller, command: &str, arguments: Value) -> Vec<Value> {
    let outcome = world.command(caller, command, arguments);
    assert!(!outcome.is_error, "{}", outcome.text);
    serde_json::from_str(&outcome.text).expect("lista JSON")
}

fn unread(world: &World, caller: &Caller) -> Vec<(String, String, i64)> {
    let mut found: Vec<_> = query(world, caller, "list_unread", json!({}))
        .iter()
        .map(|entry| {
            (
                entry["kind"].as_str().unwrap().to_string(),
                entry["reference"].as_str().unwrap().to_string(),
                entry["count"].as_i64().unwrap(),
            )
        })
        .collect();
    found.sort();
    found
}

fn entry(kind: &str, reference: &str, count: i64) -> (String, String, i64) {
    (kind.to_string(), reference.to_string(), count)
}

#[test]
fn nao_lidas_contam_so_o_time_por_conversa_e_por_projeto() {
    let world = world();
    let a = world.project("a");
    let b = world.project("b");
    let leader_a = world.leader(a);
    let leader_b = world.leader(b);
    let dev = channel(&world, a, "dev");
    let dev_ref = dev.to_string();
    say(&world, a, Speaker::User, 5, None, None);
    argo_says(&world, a, 10, None, None);
    argo_says(&world, a, 20, Some(dev), None);
    argo_says(&world, a, 30, Some(dev), Some("CARD-1"));
    let result = StoredTaskResult { objective: "x".into(), concluded: true, turns: 1, agents: vec![Agent::argo()] };
    world
        .db()
        .insert_task_result(a, Speaker::from(Agent::argo()), 40, None, Some("CARD-1"), &result)
        .expect("conclusão");

    assert_eq!(
        unread(&world, &leader_a),
        vec![entry("channel", GENERAL, 1), entry("channel", &dev_ref, 1), entry("thread", "CARD-1", 2)]
    );
    assert!(unread(&world, &leader_b).is_empty(), "o projeto b não recebeu nada");
    let foreign = world.command(&leader_b, "list_unread", json!({ "projectId": a }));
    assert!(foreign.is_error, "agente de b não lê as não lidas de a");
}

#[test]
fn excluir_canal_apaga_as_mensagens_dele_e_arquivado_nao_conta() {
    let world = world();
    let project = world.project("a");
    let leader = world.leader(project);
    let deleted = channel(&world, project, "some");
    let archived = channel(&world, project, "guardado");
    argo_says(&world, project, 10, Some(deleted), None);
    argo_says(&world, project, 15, Some(deleted), Some("CARD-1"));
    argo_says(&world, project, 20, Some(archived), None);

    world.db().delete_channel(project, deleted).expect("canal excluído");
    world.db().set_channel_archived(project, archived, true).expect("canal arquivado");

    assert_eq!(unread(&world, &leader), vec![entry("thread", "CARD-1", 1)], "a mensagem do card fica");
    let remaining: i64 = world
        .db()
        .conn()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM messages WHERE channel_id = ?1 AND item_id IS NULL", [deleted], |row| row.get(0))
        .unwrap();
    assert_eq!(remaining, 0);
}

#[test]
fn leitura_vale_ate_o_horario_marcado_e_nunca_retrocede() {
    let world = world();
    let project = world.project("a");
    let leader = world.leader(project);
    argo_says(&world, project, 10, None, None);
    argo_says(&world, project, 20, None, None);

    let mark = |until| world.db().mark_conversation_read(Some(project), ConversationKind::Channel, GENERAL, Some(until)).unwrap();
    mark(10);
    assert_eq!(unread(&world, &leader), vec![entry("channel", GENERAL, 1)]);
    mark(20);
    mark(5);
    assert!(unread(&world, &leader).is_empty(), "uma marca antiga não desfaz a leitura");
    argo_says(&world, project, 21, None, None);
    assert_eq!(unread(&world, &leader), vec![entry("channel", GENERAL, 1)]);

    let refused = world.command(
        &leader,
        "mark_conversation_read",
        json!({ "projectId": project, "kind": "channel", "reference": GENERAL }),
    );
    assert!(refused.is_error, "só a interface marca como lido");
}

// Reabre o banco como se ele ainda estivesse na versão anterior a `version`.
fn upgrade_from(world: &World, version: i64, setup: &str) -> crate::db::Db {
    let path = world.db().conn().unwrap().path().expect("banco em arquivo").to_string();
    world
        .db()
        .conn()
        .unwrap()
        .execute_batch(&format!("{setup} DELETE FROM schema_version WHERE version >= {version};"))
        .unwrap();
    crate::db::Db::open(Path::new(&path).parent().unwrap()).expect("banco migrado")
}

#[test]
fn banco_antigo_sem_tabela_e_coluna_tardias_ainda_abre() {
    let world = world();

    let reopened = upgrade_from(&world, 49, "DROP TABLE permission_results; ALTER TABLE memory_edges DROP COLUMN confidence;");

    let count = |table: &str, names: &str| -> i64 {
        let sql = format!("SELECT COUNT(*) FROM pragma_table_info('{table}') WHERE name IN ({names})");
        reopened.conn().unwrap().query_row(&sql, [], |row| row.get(0)).unwrap()
    };
    assert_eq!(count("permission_results", "'channel_id','item_id'"), 2);
    assert_eq!(count("memory_edges", "'confidence'"), 1);
}

#[test]
fn atualizacao_apaga_as_sobras_de_canais_ja_excluidos() {
    let world = world();
    let project = world.project("a");
    let kept = channel(&world, project, "fica");
    let gone = kept + 100;
    argo_says(&world, project, 10, None, None);
    argo_says(&world, project, 20, Some(kept), None);
    argo_says(&world, project, 30, Some(gone), None);
    argo_says(&world, project, 40, Some(gone), Some("CARD-1"));

    let reopened = upgrade_from(&world, 51, "");

    let times: Vec<i64> = reopened
        .conn()
        .unwrap()
        .prepare("SELECT created_at FROM messages ORDER BY created_at")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(times, vec![10, 20, 40]);
}

#[test]
fn historico_anterior_a_atualizacao_entra_como_lido() {
    let world = world();
    let project = world.project("a");
    argo_says(&world, project, 10, None, None);
    argo_says(&world, project, 20, None, Some("CARD-1"));
    let path = world.db().conn().unwrap().path().expect("banco em arquivo").to_string();
    world
        .db()
        .conn()
        .unwrap()
        .execute_batch(
            "DROP TRIGGER conversation_reads_room_deleted; DROP TABLE conversation_reads; \
             DELETE FROM schema_version WHERE version >= 50;",
        )
        .unwrap();

    let reopened = crate::db::Db::open(Path::new(&path).parent().unwrap()).expect("banco migrado");

    assert!(reopened.list_unread(None).unwrap().is_empty());
    argo_says(&world, project, 30, None, Some("CARD-1"));
    assert_eq!(reopened.list_unread(Some(project)).unwrap().len(), 1, "o que chega depois é novidade");
}

#[test]
fn threads_globais_separam_backlog_com_conversa_e_respeitam_o_projeto() {
    let world = world();
    let a = world.project("a");
    let b = world.project("b");
    let leader = world.leader(a);
    let other = world.leader(b);
    let talked = world.create(&leader, "Com conversa");
    world.create(&leader, "Sem conversa");
    world.create(&other, "De outro projeto");
    argo_says(&world, a, 10, None, Some(&talked));

    let threads = query(&world, &leader, "list_global_active_threads", json!({}));

    assert_eq!(threads.len(), 1, "{threads:?}");
    assert_eq!(threads[0]["itemId"], talked.as_str());
    assert_eq!(threads[0]["statusGroup"], "backlog");
}

struct Repo {
    root: PathBuf,
}

impl Repo {
    fn new() -> Self {
        let root = crate::test_dirs::temp_dir().join(format!(
            "vokia-unread-repo-{}-{}",
            std::process::id(),
            NEXT_REPO.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir_all(&root).unwrap();
        let repo = Self { root };
        repo.git(&["init", "-b", "main"]);
        repo.write("a.txt", "um\ndois\ntres\n");
        repo.git(&["add", "."]);
        repo.git(&["commit", "-m", "base"]);
        repo.git(&["branch", "outra"]);
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .current_dir(&self.root)
            .args(["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "-c", "core.autocrlf=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn write(&self, name: &str, content: &str) {
        fs::write(self.root.join(name), content).unwrap();
    }

    fn project(&self, world: &World) -> i64 {
        world
            .db()
            .insert_project(&NewProject {
                name: "repo",
                symbol: "folder",
                description: "",
                path: &self.root.to_string_lossy(),
                origin_kind: "folder",
                origin_repo: None,
            })
            .unwrap()
            .id
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

#[test]
fn status_git_traz_totais_so_quando_pedido_e_conta_arquivo_novo() {
    let world = world();
    let repo = Repo::new();
    let project = repo.project(&world);
    let leader = world.leader(project);
    repo.write("a.txt", "um\nDOIS\ntres\n");
    repo.write("novo.txt", "x\ny\n");
    let status = |arguments| {
        let outcome = world.command(&leader, "workspace_git_status", arguments);
        assert!(!outcome.is_error, "{}", outcome.text);
        serde_json::from_str::<Value>(&outcome.text).unwrap()
    };

    assert!(status(json!({})).get("totals").is_none());
    let with_totals = status(json!({ "projectId": project, "includeTotals": true }));

    assert_eq!(with_totals["totals"], json!({ "additions": 3, "deletions": 1 }));
}

#[test]
fn troca_de_branch_pede_confirmacao_ao_agente_e_recusa_com_agente_trabalhando() {
    let world = world();
    let repo = Repo::new();
    let project = repo.project(&world);
    let leader = world.leader(project);
    let arguments = json!({ "projectId": project, "branch": "outra" });
    let checkout = || {
        tauri::async_runtime::block_on(dispatch(world.app.handle(), None, "git_checkout_branch", arguments.clone()))
            .expect("comando registrado")
    };
    let branch = || repo.git(&["rev-parse", "--abbrev-ref", "HEAD"]);

    let asked = world.command(&leader, "git_checkout_branch", arguments.clone());
    assert!(asked.text.contains("awaiting_user_confirmation"), "{}", asked.text);
    assert_eq!(branch(), "main");

    let key = SessionKey { project_id: project, agent: Agent::argo() };
    let state = world.app.state::<AppState>();
    state.flow.lock().unwrap().pending.insert(key.clone(), VecDeque::new());
    assert!(checkout().is_err());
    assert_eq!(branch(), "main", "com agente trabalhando nada muda");

    state.flow.lock().unwrap().pending.remove(&key);
    checkout().expect("troca liberada");
    assert_eq!(branch(), "outra");
}

// Sem separador, o git trata um nome que não é branch como caminho e descarta as alterações do arquivo.
#[test]
fn troca_de_branch_com_nome_de_arquivo_nao_descarta_alteracoes() {
    let world = world();
    let repo = Repo::new();
    let project = repo.project(&world);
    repo.write("a.txt", "trabalho não salvo\n");
    let arguments = json!({ "projectId": project, "branch": "a.txt" });

    let outcome = tauri::async_runtime::block_on(dispatch(world.app.handle(), None, "git_checkout_branch", arguments))
        .expect("comando registrado");

    assert!(outcome.is_err());
    assert_eq!(fs::read_to_string(repo.root.join("a.txt")).unwrap(), "trabalho não salvo\n");
}
