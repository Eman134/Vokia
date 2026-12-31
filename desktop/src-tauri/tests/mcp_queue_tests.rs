// Falhas cobertas: troca com item de outro projeto, card ou canal; NULL e 0 tratados como canais diferentes; chamada
// sem scope rejeitada; scope inválido caindo no padrão; Tauri e vokia-cli divergindo do commands/call. Na edição:
// anexos perdidos ao mudar só o texto, lista nova ou vazia ignorada e pedido saindo do lugar. Na listagem: só ids (sem o
// que a edição precisa), anexo de outro projeto ou inexistente devolvido, ordem trocada e anexo da fila apagado como
// rascunho quando o app reabre.
use serde_json::{json, Value};

use super::backlog_tests::{world, Caller, World};
use super::search_workspace_tests::vokia_cli_bin;
use super::support::run;
use crate::agents::Agent;
use crate::attachments::{self, Attachment};
use crate::db::QueueScope;

const MOVE: &str = "move_queued_request";
const UPDATE: &str = "update_queued_request";
const LIST: &str = "list_queued_requests";
const INITIAL: [&str; 8] = [
    "alheio", "geral-a", "card-a", "canal-a", "geral-b", "card-b", "canal-b", "outro-card",
];

struct Queue {
    world: World,
    flint: Caller,
    ids: Vec<i64>,
}

fn queue() -> Queue {
    let world = world();
    let project = world.project("a");
    let other = world.project("b");
    let flint = world.agent("flint", "Flint", project);
    let origins: [(i64, Option<i64>, Option<&str>); 8] = [
        (other, None, None),
        (project, None, None),
        (project, None, Some("010")),
        (project, Some(5), None),
        (project, Some(0), None),
        (project, Some(5), Some("010")),
        (project, Some(5), None),
        (project, None, Some("011")),
    ];
    let ids = INITIAL
        .iter()
        .zip(origins)
        .map(|(text, (project_id, channel, item))| {
            world
                .db()
                .enqueue_queued_request(project_id, &Agent::argo(), text, channel, item, &[], true, None)
                .unwrap()
                .id
        })
        .collect();
    Queue { world, flint, ids }
}

impl Queue {
    fn id(&self, text: &str) -> i64 {
        self.ids[INITIAL.iter().position(|entry| *entry == text).unwrap()]
    }

    fn order(&self) -> Vec<String> {
        let queued = self.world.db().list_queued_requests().unwrap();
        queued.into_iter().map(|request| request.text).collect()
    }

    fn arguments(&self, text: &str, direction: &str, scope: Option<&str>) -> Value {
        let mut arguments = json!({ "id": self.id(text), "direction": direction });
        if let Some(scope) = scope {
            arguments["scope"] = json!(scope);
        }
        arguments
    }

    fn moved(&self, text: &str, direction: &str, scope: Option<&str>) -> bool {
        self.confirmed(MOVE, self.arguments(text, direction, scope))
    }

    fn confirmed(&self, command: &str, arguments: Value) -> bool {
        let outcome = self.world.command(&self.flint, command, arguments);
        assert!(!outcome.is_error, "{}", outcome.text);
        serde_json::from_str(&outcome.text).expect("booleano")
    }

    fn content(&self, id: i64) -> (String, Vec<String>) {
        let queued = self.world.db().list_queued_requests().unwrap();
        let request = queued.into_iter().find(|request| request.id == id).expect("pedido na fila");
        (request.text, request.attachments)
    }

    fn attachment(&self, project_id: i64, name: &str) -> Attachment {
        attachments::save_bytes(self.world.db(), &self.world.dir, project_id, name, b"conteudo").unwrap()
    }

    fn attach(&self, text: &str, ids: &[&str]) {
        let arguments = json!({ "id": self.id(text), "text": text, "attachments": ids });
        assert!(self.confirmed(UPDATE, arguments));
    }

    fn listed_items(&self, listing: &str, text: &str) -> Value {
        let listing: Value = serde_json::from_str(listing).expect("lista em JSON");
        let entries = listing.as_array().expect("lista");
        let entry = entries.iter().find(|entry| entry["id"] == self.id(text)).expect("pedido listado");
        entry["attachmentItems"].clone()
    }

    fn cli(&self, command: &str, arguments: &[&str]) -> String {
        let bin = vokia_cli_bin();
        let output = run(async {
            tokio::process::Command::new(&bin)
                .args(["cmd", command])
                .args(arguments)
                .env("VOKIA_URL", self.world.server.url())
                .env("VOKIA_TOKEN", self.flint.token.as_str())
                .output()
                .await
        })
        .expect("vokia-cli executa");
        let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
        assert!(output.status.success(), "{stdout}{}", String::from_utf8_lossy(&output.stderr));
        stdout
    }
}

fn swapped(first: &str, second: &str) -> Vec<String> {
    INITIAL
        .iter()
        .map(|text| match *text {
            text if text == first => second,
            text if text == second => first,
            text => text,
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn escopo_de_projeto_e_o_padrao_e_pula_itens_de_outro_projeto() {
    let queue = queue();
    assert!(!queue.moved("geral-a", "up", None));
    assert!(!queue.moved("geral-a", "up", Some("project")));
    assert_eq!(queue.order(), INITIAL);

    assert!(queue.moved("card-a", "up", None));
    assert_eq!(queue.order(), swapped("geral-a", "card-a"));
    assert!(queue.moved("card-a", "down", Some("project")));
    assert_eq!(queue.order(), INITIAL);

    let with_null = json!({ "id": queue.id("canal-a"), "direction": "down", "scope": null });
    let outcome = queue.world.command(&queue.flint, MOVE, with_null);
    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(queue.order(), swapped("canal-a", "geral-b"));
}

#[test]
fn escopo_de_conversa_troca_so_dentro_do_card_ou_do_canal() {
    for (text, direction, neighbor) in [
        ("card-a", "down", "card-b"),
        ("card-b", "up", "card-a"),
        ("geral-a", "down", "geral-b"),
        ("geral-b", "up", "geral-a"),
        ("canal-a", "down", "canal-b"),
        ("canal-b", "up", "canal-a"),
    ] {
        let queue = queue();
        assert!(queue.moved(text, direction, Some("conversation")), "{text} {direction}");
        assert_eq!(queue.order(), swapped(text, neighbor), "{text} {direction}");
    }
}

#[test]
fn sem_vizinho_no_escopo_ou_id_inexistente_nao_move() {
    let queue = queue();
    for (text, direction) in [
        ("geral-a", "up"),
        ("geral-b", "down"),
        ("card-a", "up"),
        ("card-b", "down"),
        ("canal-a", "up"),
        ("canal-b", "down"),
        ("outro-card", "up"),
    ] {
        assert!(!queue.moved(text, direction, Some("conversation")), "{text} {direction}");
    }
    let missing = queue.world.db().move_queued_request(i64::MAX, "up", QueueScope::Project);
    assert!(!missing.unwrap());
    assert_eq!(queue.order(), INITIAL);
}

#[test]
fn escopo_invalido_e_recusado_sem_mover() {
    let queue = queue();
    let outcome = queue.world.command(&queue.flint, MOVE, queue.arguments("card-a", "up", Some("channel")));
    assert!(outcome.is_error, "{}", outcome.text);
    assert!(outcome.text.contains("unknown variant `channel`"), "{}", outcome.text);
    assert_eq!(queue.order(), INITIAL);
}

#[test]
fn comando_tauri_respeita_o_escopo_e_aceita_a_chamada_sem_ele() {
    let queue = queue();
    let app = queue.world.app.handle();
    let call = |text: &str, scope: Option<QueueScope>| {
        crate::commands::team::move_queued_request(app.clone(), queue.id(text), "down".into(), scope).unwrap()
    };

    assert!(call("card-a", Some(QueueScope::Conversation)));
    assert_eq!(queue.order(), swapped("card-a", "card-b"));
    assert!(!call("outro-card", None));
    assert!(call("canal-b", None));
    assert_eq!(queue.order().last().map(String::as_str), Some("canal-b"));
}

#[test]
fn vokia_cli_move_com_e_sem_escopo() {
    let queue = queue();
    let id = queue.id("card-a").to_string();
    let flags = ["--id", &id, "--direction", "down", "--scope", "conversation"];
    assert!(queue.cli(MOVE, &flags).contains("true"));
    assert_eq!(queue.order(), swapped("card-a", "card-b"));

    let legacy = queue.arguments("geral-a", "up", None).to_string();
    assert!(queue.cli(MOVE, &["--json", &legacy]).contains("false"));
    assert_eq!(queue.order(), swapped("card-a", "card-b"));
}

#[test]
fn edicao_troca_texto_e_anexos_sem_tirar_o_pedido_do_lugar() {
    let queue = queue();
    let id = queue.id("card-a");
    let edit = |arguments: Value| assert!(queue.confirmed(UPDATE, arguments));
    let expect = |text: &str, attachments: &[&str]| {
        let attachments: Vec<String> = attachments.iter().map(|entry| entry.to_string()).collect();
        assert_eq!(queue.content(id), (text.to_string(), attachments));
    };

    edit(json!({ "id": id, "text": "com anexos", "attachments": ["att-1", "att-2"] }));
    expect("com anexos", &["att-1", "att-2"]);
    edit(json!({ "id": id, "text": "só o texto" }));
    expect("só o texto", &["att-1", "att-2"]);
    edit(json!({ "id": id, "text": "nulo", "attachments": null }));
    expect("nulo", &["att-1", "att-2"]);
    edit(json!({ "id": id, "text": "sem anexos", "attachments": [] }));
    expect("sem anexos", &[]);

    let app = queue.world.app.handle().clone();
    let replaced = Some(vec!["att-3".to_string()]);
    assert!(crate::commands::team::update_queued_request(app, id, "pela tela".into(), replaced).unwrap());
    expect("pela tela", &["att-3"]);

    let from_cli = json!({ "id": id, "text": "pela cli", "attachments": ["att-4"] }).to_string();
    assert!(queue.cli(UPDATE, &["--json", &from_cli]).contains("true"));
    expect("pela cli", &["att-4"]);

    let missing = queue.ids.iter().max().unwrap() + 1;
    let outcome = queue.world.db().update_queued_request(missing, "x", None);
    assert!(!outcome.unwrap());
    let listed = queue.world.db().list_queued_requests().unwrap();
    assert_eq!(listed.iter().map(|request| request.id).collect::<Vec<_>>(), queue.ids);
}

fn item(attachment: &Attachment) -> Value {
    json!({
        "id": attachment.id,
        "name": attachment.name,
        "kind": attachment.kind,
        "size": attachment.size,
        "path": attachment.path,
    })
}

#[test]
fn listagem_devolve_os_anexos_do_projeto_do_pedido_nas_tres_superficies() {
    let queue = queue();
    let project = queue.flint.project_id;
    let other = queue.world.db().list_queued_requests().unwrap()[0].project_id;
    let image = queue.attachment(project, "tela.png");
    let document = queue.attachment(project, "spec.pdf");
    let foreign = queue.attachment(other, "alheio.txt");
    queue.attach("card-a", &[&document.id, "inexistente", &foreign.id, &image.id]);

    let expected = json!([item(&document), item(&image)]);
    let outcome = queue.world.command(&queue.flint, LIST, json!({}));
    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(queue.listed_items(&outcome.text, "card-a"), expected);
    assert_eq!(queue.listed_items(&outcome.text, "card-b"), json!([]));
    assert_eq!(queue.content(queue.id("card-a")).1.len(), 4);

    assert_eq!(queue.listed_items(&queue.cli(LIST, &[]), "card-a"), expected);

    let listed = crate::commands::team::list_queued_requests(queue.world.app.handle().clone()).unwrap();
    let listed = serde_json::to_string(&listed).unwrap();
    assert_eq!(queue.listed_items(&listed, "card-a"), expected);
}

#[test]
fn anexo_de_pedido_na_fila_sobrevive_a_reabertura_do_app() {
    let queue = queue();
    let project = queue.flint.project_id;
    let queued = queue.attachment(project, "na-fila.png");
    let draft = queue.attachment(project, "rascunho.png");
    queue.attach("card-a", &[&queued.id]);
    let exists = |file: &Attachment| std::path::Path::new(&file.path).exists();
    let reopen = || attachments::purge_unsent(queue.world.db(), &queue.world.dir).unwrap();
    let listed = || queue.world.command(&queue.flint, LIST, json!({})).text;

    reopen();
    assert!(exists(&queued), "anexo de pedido na fila não é rascunho");
    assert!(!exists(&draft));
    assert_eq!(queue.listed_items(&listed(), "card-a"), json!([item(&queued)]));

    assert!(queue.world.db().remove_queued_request(queue.id("card-a")).unwrap());
    reopen();
    assert!(!exists(&queued), "sem pedido na fila o anexo volta a ser sobra");
}
