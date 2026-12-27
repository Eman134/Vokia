use std::collections::VecDeque;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use serde_json::{json, Value};
use tauri::Manager;

use super::backlog_tests::{world, Caller, World};
use crate::agents::Agent;
use crate::commands::dispatcher::dispatch;
use crate::db::{ConversationKind, NewEphemeralRoom, NewProject, StoredTaskResult};
use crate::events::Speaker;
use crate::session_key::SessionKey;
use crate::state::AppState;

static NEXT_REPO: AtomicU32 = AtomicU32::new(0);

const GENERAL: &str = "0";
const AFTER_CONCLUSION: u64 = 4_000_000_000_000;
const CLOCK_STEP: Duration = Duration::from_millis(5);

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

fn move_as_user(world: &World, project: i64, card: &str, column: &str) {
    let arguments = json!({ "projectId": project, "id": card, "column": column });
    tauri::async_runtime::block_on(dispatch(world.app.handle(), None, "move_backlog_item", arguments))
        .expect("comando registrado")
        .expect("card movido");
}

#[test]
fn thread_de_card_concluida_fica_lida_e_nao_pinga() {
    let world = world();
    let project = world.project("a");
    let leader = world.leader(project);
    let by_user = world.create(&leader, "Concluída pelo usuário");
    let by_validation = world.create(&leader, "Concluída pela validação");
    let open = world.create(&leader, "Segue aberta");
    for card in [&by_user, &by_validation, &open] {
        argo_says(&world, project, 10, None, Some(card));
    }

    move_as_user(&world, project, &by_user, "Done");
    world.db().close_card(project, &by_validation, "automatico").expect("validação conclui");
    argo_says(&world, project, AFTER_CONCLUSION, None, Some(&by_user));
    assert_eq!(unread(&world, &leader), vec![entry("thread", &open, 1)]);

    move_as_user(&world, project, &by_user, "In review");
    move_as_user(&world, project, &by_validation, "In review");
    let mut reopened = vec![entry("thread", &by_user, 1), entry("thread", &open, 1)];
    reopened.sort();
    assert_eq!(unread(&world, &leader), reopened, "reabrir não ressuscita o que a conclusão marcou como lido");
}

#[test]
fn conversa_sem_card_concluida_fica_lida_e_nao_pinga() {
    let world = world();
    let project = world.project("a");
    let leader = world.leader(project);
    let draft: NewEphemeralRoom =
        serde_json::from_value(json!({ "kind": "chat", "title": "Feita", "projectId": project })).unwrap();
    let room = world.db().create_ephemeral_room(&draft).expect("conversa de teste").id;
    let reply = || {
        world.db().append_ephemeral_message(&room, "argo", "user", "texto", None, None).expect("resposta de teste");
    };
    reply();
    assert_eq!(unread(&world, &leader), vec![entry("room", &room, 1)]);

    world.db().set_ephemeral_room_concluded(&room, true).expect("concluir");
    std::thread::sleep(CLOCK_STEP);
    reply();
    assert!(unread(&world, &leader).is_empty());

    world.db().set_ephemeral_room_concluded(&room, false).expect("reabrir");
    assert_eq!(unread(&world, &leader), vec![entry("room", &room, 1)], "só a resposta que chegou depois volta");
}

#[test]
fn canais_recentes_juntam_projetos_mesmo_lidos_e_ignoram_cards_e_arquivados() {
    let world = world();
    let a = world.project("a");
    let b = world.project("b");
    let dev = channel(&world, a, "dev");
    let archived = channel(&world, a, "guardado");
    channel(&world, b, "vazio");
    argo_says(&world, a, 10, None, None);
    argo_says(&world, a, 20, Some(dev), None);
    say(&world, b, Speaker::User, 30, None, None);
    argo_says(&world, a, 40, Some(archived), None);
    argo_says(&world, a, 50, Some(dev), Some("CARD-1"));
    world.db().set_channel_archived(a, archived, true).expect("canal arquivado");
    world.db().mark_conversation_read(Some(a), ConversationKind::Channel, &dev.to_string(), Some(20)).unwrap();

    let recent: Vec<_> = world
        .db()
        .list_recent_channels()
        .unwrap()
        .into_iter()
        .map(|entry| (entry.project_id, entry.channel_id, entry.name, entry.last_message_at))
        .collect();

    assert_eq!(recent, vec![(b, 0, None, 30), (a, dev, Some("dev".to_string()), 20), (a, 0, None, 10)]);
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
