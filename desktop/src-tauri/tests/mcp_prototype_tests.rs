use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tauri::Listener;

use super::backlog_tests::{world, Caller, World};
use crate::events::EVENT_NAME;

const SKELETON: &str = "<!DOCTYPE html><html><head><style>.hero{padding:8px}</style></head><body><main><h1 class=\"hero\">Antes</h1><p>Um</p><p>Um</p></main></body></html>";
// Espelha FRAME_GAP de commands/prototype/model.rs (compartilhado com o frontend); o teste não importa a produção.
const FRAME_GAP_PX: i64 = 96;
const PNG_1X1: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

// Falhas cobertas: âncora ambígua editando o lugar errado, patch parcial gravado quando uma âncora falta, revisão que
// não avança, snapshot por chamada (em vez de por turno) e desfazer que não volta tudo, autor diferente do agente que
// chamou (cursor errado na tela), data URI de asset vazando para o agente, exportação sem tokens/asset, inspeção que
// nunca responde ou screenshot que não vira arquivo, e comentário que o agente não enxerga.

fn ok(world: &World, who: &Caller, name: &str, arguments: Value) -> Value {
    let outcome = world.command(who, name, arguments);
    assert!(!outcome.is_error, "{name}: {}", outcome.text);
    serde_json::from_str(&outcome.text).unwrap_or_else(|_| json!({ "text": outcome.text }))
}

fn frame_html(world: &World, who: &Caller, id: &str) -> String {
    let read = ok(world, who, "prototype_read_layers", json!({ "id": id, "frameId": "frame-main" }));
    read["document"]["frames"][0]["html"].as_str().unwrap_or_default().to_string()
}

fn prototype(world: &World, who: &Caller) -> String {
    let created = ok(world, who, "create_artifact", json!({ "kind": "prototipo", "title": "Tela", "body": SKELETON }));
    created["id"].as_str().expect("id do protótipo").to_string()
}

fn capture_events(world: &World) -> Arc<Mutex<Vec<Value>>> {
    let events: Arc<Mutex<Vec<Value>>> = Arc::default();
    let sink = events.clone();
    world.app.handle().listen(EVENT_NAME, move |event| {
        if let Ok(value) = serde_json::from_str::<Value>(event.payload()) {
            sink.lock().unwrap().push(value);
        }
    });
    events
}

#[test]
fn patch_incremental_e_atomico_avanca_revisao_e_avisa_html_incompleto() {
    let world = world();
    let project = world.project("proto_patch");
    let argo = world.leader(project);
    let id = prototype(&world, &argo);

    let ambiguous = world.command(&argo, "prototype_patch_frame", json!({
        "id": id, "frameId": "frame-main",
        "operations": [{ "op": "append", "html": "<footer>novo</footer>" }, { "op": "replace", "find": "<p>Um</p>", "html": "<p>Dois</p>" }]
    }));
    assert!(ambiguous.is_error, "âncora repetida sem all deveria recusar");
    assert!(ambiguous.text.contains('2'), "{}", ambiguous.text);
    assert_eq!(frame_html(&world, &argo, &id), SKELETON, "nada deveria ser gravado quando uma operação falha");

    let first = ok(&world, &argo, "prototype_patch_frame", json!({
        "id": id, "frameId": "frame-main",
        "operations": [{ "op": "replace", "find": "<p>Um</p>", "html": "<p>Dois</p>", "all": true }, { "op": "append", "html": "<section><div>parcial" }]
    }));
    let second = ok(&world, &argo, "prototype_patch_frame", json!({
        "id": id, "frameId": "frame-main",
        "operations": [{ "op": "replace", "find": "parcial", "html": "parcial</div></section>" }]
    }));

    assert_eq!(second["revision"].as_i64(), first["revision"].as_i64().map(|r| r + 1));
    let warnings = first["warnings"].to_string();
    assert!(warnings.contains("<section>") && warnings.contains("<div>"), "{warnings}");
    assert_eq!(second["warnings"], json!([]), "fechar as tags limpa o aviso");
    let html = frame_html(&world, &argo, &id);
    assert!(!html.contains("<p>Um</p>") && html.matches("<p>Dois</p>").count() == 2, "{html}");
    let body_close = html.find("</body>").expect("</body>");
    assert!(html.find("<section>").expect("seção anexada") < body_close, "append entra antes de </body>");
}

#[test]
fn turno_do_agente_vira_um_snapshot_e_desfazer_volta_tudo_com_autor_no_evento() {
    let world = world();
    let project = world.project("proto_turn");
    let argo = world.leader(project);
    let id = prototype(&world, &argo);
    let events = capture_events(&world);

    for (find, html) in [("Antes", "Depois"), ("Depois", "Depois de novo")] {
        ok(&world, &argo, "prototype_patch_frame", json!({
            "id": id, "frameId": "frame-main", "focus": "h1.hero",
            "operations": [{ "op": "replace", "find": find, "html": html }]
        }));
    }
    std::thread::sleep(std::time::Duration::from_millis(200));

    let versions = world.db().list_artifact_versions(project, &id).unwrap();
    assert_eq!(versions.iter().filter(|v| v.author.as_deref() == Some("argo")).count(), 1, "um snapshot por turno");
    let changed: Vec<Value> = events.lock().unwrap().iter().filter(|e| e["type"] == "prototype-changed").cloned().collect();
    assert!(changed.iter().any(|e| e["author"] == "argo" && e["focus"] == "h1.hero" && e["frameId"] == "frame-main"), "{changed:?}");

    ok(&world, &argo, "prototype_undo_turn", json!({ "id": id }));
    assert_eq!(frame_html(&world, &argo, &id), SKELETON, "desfazer volta ao estado anterior ao turno inteiro");
}

#[test]
fn comentario_e_asset_aparecem_para_o_agente_sem_vazar_dados_e_exportacao_embute_tudo() {
    let world = world();
    let project = world.project_in_dir("proto_assets");
    let argo = world.leader(project);
    let id = prototype(&world, &argo);

    let comments = ok(&world, &argo, "prototype_comment", json!({ "id": id, "action": "add", "frameId": "frame-main", "selector": "h1.hero", "text": "Título maior" }));
    let comment_id = comments["comments"][0]["id"].as_str().expect("id do comentário").to_string();
    assert_eq!(comments["comments"][0]["author"], "argo");
    ok(&world, &argo, "prototype_put_asset", json!({ "id": id, "name": "logo.png", "dataUri": PNG_1X1 }));
    ok(&world, &argo, "prototype_patch_frame", json!({ "id": id, "frameId": "frame-main", "operations": [{ "op": "append", "html": "<img src=\"asset:logo.png\" alt=\"Logo\">" }] }));

    let read = ok(&world, &argo, "prototype_read_layers", json!({ "id": id }));
    let tree = read["tree"].as_str().unwrap_or_default();
    assert!(tree.contains("Título maior") && tree.contains("asset:logo.png"), "{tree}");
    assert!(!read.to_string().contains("iVBORw0KGgo"), "o agente não recebe o conteúdo do asset");

    ok(&world, &argo, "prototype_comment", json!({ "id": id, "action": "resolve", "commentId": comment_id }));
    let after = ok(&world, &argo, "prototype_read_layers", json!({ "id": id }));
    assert!(!after["tree"].as_str().unwrap_or_default().contains("Título maior"), "resolvido sai da leitura");

    let dir = world.dir.join("export-proto");
    let exported = ok(&world, &argo, "prototype_export", json!({ "id": id, "dir": dir.display().to_string() }));
    assert_eq!(exported["files"].as_array().map(Vec::len), Some(3), "index + frame principal + frame de design");
    let frame = std::fs::read_to_string(dir.join("frame-main.html")).expect("frame exportado");
    assert!(frame.contains("--p-accent") && frame.contains("iVBORw0KGgo") && frame.contains("data-go-to"), "tokens, asset e navegação embutidos");
}

#[test]
fn inspecao_pede_a_janela_e_devolve_relatorio_com_screenshot_em_arquivo() {
    let world = world();
    let project = world.project("proto_inspect");
    let argo = world.leader(project);
    let id = prototype(&world, &argo);
    let handle = world.app.handle().clone();
    world.app.handle().listen(EVENT_NAME, move |event| {
        let Ok(value) = serde_json::from_str::<Value>(event.payload()) else { return };
        if value["type"] != "prototype-inspect-requested" {
            return;
        }
        assert!(value["html"].as_str().unwrap_or_default().contains("Antes"), "a janela recebe o HTML do frame");
        let request_id = value["requestId"].as_str().unwrap_or_default().to_string();
        let handle = handle.clone();
        std::thread::spawn(move || {
            let report = json!({ "errors": ["ReferenceError: x"], "layout": { "overflowX": true }, "screenshotPng": PNG_1X1 });
            let args = serde_json::from_value(json!({ "requestId": request_id, "report": report })).unwrap();
            crate::commands::prototype::prototype_submit_inspection_exec(&handle, args).unwrap();
        });
    });

    let report = ok(&world, &argo, "prototype_inspect_frame", json!({ "id": id, "frameId": "frame-main", "screenshot": true }));

    assert_eq!(report["errors"][0], "ReferenceError: x");
    assert_eq!(report["frameId"], "frame-main");
    assert!(report.get("screenshotPng").is_none(), "o base64 não volta para o agente");
    let path = report["screenshotPath"].as_str().expect("caminho do PNG");
    assert!(std::fs::metadata(path).map(|m| m.len() > 0).unwrap_or(false), "PNG gravado em {path}");
}

fn frame_of(result: &Value, frame_id: &str) -> Value {
    result["frames"].as_array().expect("frames").iter().find(|f| f["id"] == json!(frame_id)).cloned().expect("frame")
}

// Falhas cobertas: frame novo sem posição caindo em (0, 0) por cima do primeiro, e posição explícita ignorada.
#[test]
fn frame_novo_sem_posicao_entra_a_direita_e_posicao_explicita_vale() {
    let world = world();
    let project = world.project("proto_posicao");
    let argo = world.leader(project);
    let id = prototype(&world, &argo);
    let base = ok(&world, &argo, "prototype_put_frame", json!({ "id": id, "frameId": "frame-main", "title": "Principal", "width": 400, "x": 0, "y": 0 }));
    assert_eq!(base["frameId"], json!("frame-main"));

    let placed = ok(&world, &argo, "prototype_put_frame", json!({ "id": id, "frameId": "frame-b", "title": "B", "width": 300, "html": SKELETON }));
    assert!(placed.get("body").is_none(), "a escrita não devolve o documento: {placed}");
    let others = placed["frames"].as_array().expect("frames").iter().filter(|f| f["id"] != json!("frame-b"));
    let right_edge = others.map(|f| f["x"].as_i64().unwrap() + f["width"].as_i64().unwrap() + FRAME_GAP_PX).max().unwrap();
    assert_eq!(frame_of(&placed, "frame-b")["x"], json!(right_edge), "entra FRAME_GAP_PX à direita do frame mais à direita");

    let moved = ok(&world, &argo, "prototype_put_frame", json!({ "id": id, "frameId": "frame-b", "title": "B", "x": 120, "y": 600 }));
    let frame = frame_of(&moved, "frame-b");
    assert_eq!((frame["x"].clone(), frame["y"].clone()), (json!(120), json!(600)));
    assert!(frame.get("html").is_none(), "{moved}");
    let read = ok(&world, &argo, "prototype_read_layers", json!({ "id": id, "frameId": "frame-b" }));
    assert!(read.to_string().contains("Antes"), "mover não apaga o HTML");
}

// Falhas cobertas: protótipo nascendo sem frame de design, variáveis do design fora das telas exportadas e
// tela que não herda a troca de cor feita no design.
#[test]
fn prototipo_nasce_com_frame_de_design_que_vale_para_todas_as_telas() {
    let world = world();
    let project = world.project_in_dir("proto_design");
    let argo = world.leader(project);
    let id = prototype(&world, &argo);

    let layers = ok(&world, &argo, "prototype_read_layers", json!({ "id": id, "frameId": "frame-design" }));
    let frames = layers["document"]["frames"].as_array().expect("frames").clone();
    let design = frames.iter().find(|f| f["id"] == json!("frame-design")).and_then(|f| f["html"].as_str()).unwrap_or_default().to_string();
    assert!(design.contains("<style data-design-tokens>") && design.contains("--p-accent"), "{design}");

    let recolored = design.replace("--p-accent: #c94a1d", "--p-accent: #123456");
    ok(&world, &argo, "prototype_put_frame", json!({ "id": id, "frameId": "frame-design", "title": "Design", "html": recolored }));
    let dir = world.dir.join("export-design");
    ok(&world, &argo, "prototype_export", json!({ "id": id, "dir": dir.display().to_string() }));
    let main = std::fs::read_to_string(dir.join("frame-main.html")).expect("tela exportada");
    assert!(main.contains("--p-accent: #123456"), "a tela exportada usa as variáveis do frame de design");
    // Os tokens de partida não podem vencer a paleta que a própria tela declara em :root (tela escura virava clara).
    let base = main.find(":where(:root)").expect("tokens de partida com especificidade zero");
    assert!(base < main.find("--p-accent: #123456").unwrap(), "o bloco do frame de design vem depois dos tokens");

}

fn flow_warnings(world: &World, who: &Caller, id: &str) -> Vec<String> {
    let read = ok(world, who, "prototype_read_layers", json!({ "id": id }));
    read["flowWarnings"].as_array().expect("flowWarnings").iter().map(|item| item.as_str().unwrap_or_default().to_string()).collect()
}

#[test]
fn auditoria_de_fluxo_aponta_tela_solta_sem_saida_e_ancora_morta_e_fica_limpa_quando_ligado() {
    let world = world();
    let project = world.project("proto_flow");
    let argo = world.leader(project);
    let id = prototype(&world, &argo);
    assert!(flow_warnings(&world, &argo, &id).is_empty(), "uma tela só não tem fluxo a auditar");

    let put = ok(&world, &argo, "prototype_put_frame", json!({
        "id": id, "frameId": "tela-2", "title": "Detalhe",
        "html": "<!DOCTYPE html><html><body><a href=\"#\">Voltar</a><a href=\"https://x.test/a\">Ajuda</a></body></html>"
    }));
    let warnings = put["warnings"].to_string();
    assert!(warnings.contains("data-go-to") && warnings.contains('1'), "âncora com href=\"#\" deveria avisar uma vez: {warnings}");

    let flow = flow_warnings(&world, &argo, &id).join("\n");
    assert!(flow.contains("#tela-2"), "tela que ninguém alcança deveria ser apontada: {flow}");
    assert!(flow.contains("#frame-main") && flow.contains("#tela-2"), "telas sem saída deveriam ser listadas: {flow}");
    assert!(!flow.contains("frame-design"), "o frame de design não é tela: {flow}");

    ok(&world, &argo, "prototype_patch_frame", json!({
        "id": id, "frameId": "frame-main", "operations": [{ "op": "append", "html": "<a data-go-to=\"tela-2\">Abrir</a>" }]
    }));
    ok(&world, &argo, "prototype_patch_frame", json!({
        "id": id, "frameId": "tela-2", "operations": [{ "op": "replace", "find": "<a href=\"#\">Voltar</a>", "html": "<a data-go-to=\"frame-main\">Voltar</a>" }]
    }));
    assert!(flow_warnings(&world, &argo, &id).is_empty(), "fluxo ligado nos dois sentidos fica limpo");
}

fn patch(world: &World, who: &Caller, id: &str, find: &str, html: &str, author: Option<&str>) {
    let mut arguments = json!({
        "id": id, "frameId": "frame-main",
        "operations": [{ "op": "replace", "find": find, "html": html }]
    });
    if let Some(author) = author {
        arguments["author"] = json!(author);
    }
    ok(world, who, "prototype_patch_frame", arguments);
}

fn snapshots_of(world: &World, project: i64, id: &str, author: &str) -> Vec<i64> {
    let versions = world.db().list_artifact_versions(project, id).unwrap();
    versions.into_iter().filter(|v| v.author.as_deref() == Some(author)).map(|v| v.id).collect()
}

// Falhas cobertas: o histórico sem o pedido/resposta do turno, dois turnos seguidos do mesmo agente fundidos num
// snapshot só (a janela de tempo engolia o segundo), o turno de outro agente ou um turno posterior sobrescrevendo a
// conversa de um snapshot já fechado, e a edição do usuário ganhando uma conversa que ela não teve.
#[test]
fn historico_do_prototipo_mostra_a_conversa_de_cada_turno_do_agente() {
    let world = world();
    let project = world.project("proto_turns");
    let argo = world.leader(project);
    let id = prototype(&world, &argo);
    let db = world.db();
    let turn_start = || crate::orchestrator::now_millis().unwrap() as i64 - 1_000;

    let first_start = turn_start();
    patch(&world, &argo, &id, "Antes", "Depois", None);
    db.attach_turn_to_artifact_versions(project, "vexa", first_start, "pedido da vexa", "resposta da vexa").unwrap();
    db.attach_turn_to_artifact_versions(project, "argo", first_start, "Deixe o título azul", "Título agora azul").unwrap();

    let second_start = turn_start();
    patch(&world, &argo, &id, "Depois", "Final", None);
    db.attach_turn_to_artifact_versions(project, "argo", second_start, "Aumente o título", "Título maior").unwrap();
    patch(&world, &argo, &id, "Um</p><p>Um", "Um</p><p>Dois", Some("user"));

    let argo_snapshots = snapshots_of(&world, project, &id, "argo");
    assert_eq!(argo_snapshots.len(), 2, "cada turno encerrado do agente abre o próprio snapshot: {argo_snapshots:?}");
    assert_eq!(snapshots_of(&world, project, &id, "user").len(), 1, "a edição do usuário também guarda o estado anterior");

    let turns = ok(&world, &argo, "prototype_turns", json!({ "id": id }));
    let by_version = |version: i64| turns.as_array().unwrap().iter().find(|turn| turn["versionId"] == version).cloned();
    assert_eq!(turns.as_array().unwrap().len(), 2, "só os snapshots de turno de agente têm conversa: {turns}");
    let (second, first) = (by_version(argo_snapshots[0]).unwrap(), by_version(argo_snapshots[1]).unwrap());
    assert_eq!((first["prompt"].as_str(), first["response"].as_str()), (Some("Deixe o título azul"), Some("Título agora azul")));
    assert_eq!((second["prompt"].as_str(), second["response"].as_str()), (Some("Aumente o título"), Some("Título maior")));
}

// Falha coberta: o agente assina "Argo", o turno se encerra por "argo"; os dois pedidos viravam um turno só e desfazer
// o segundo apagava também o primeiro.
#[test]
fn desfazer_volta_so_o_ultimo_pedido_mesmo_com_o_agente_assinando_pelo_nome() {
    let world = world();
    let project = world.project("proto_undo_name");
    let argo = world.leader(project);
    let id = prototype(&world, &argo);
    let start = crate::orchestrator::now_millis().unwrap() as i64 - 1_000;
    patch(&world, &argo, &id, "Antes", "Entrar", Some("Argo"));
    world.db().attach_turn_to_artifact_versions(project, "argo", start, "Crie o botão", "Criado").unwrap();
    patch(&world, &argo, &id, "Entrar", "Acessar minha conta", Some("Argo"));

    ok(&world, &argo, "prototype_undo_turn", json!({ "id": id, "agent": "Argo" }));

    assert!(frame_html(&world, &argo, &id).contains("Entrar"), "{}", frame_html(&world, &argo, &id));
}

// Os arquivos em disco vencem o banco na leitura: quem muda o corpo por fora do protótipo precisa regravá-los.
#[test]
fn restaurar_editar_e_duplicar_mudam_o_que_o_prototipo_mostra() {
    let world = world();
    let project = world.project("proto_mirror");
    let argo = world.leader(project);
    let id = prototype(&world, &argo);
    patch(&world, &argo, &id, "Antes", "Depois", None);
    let original = world.db().list_artifact_versions(project, &id).unwrap().last().unwrap().id;

    let copy = ok(&world, &argo, "duplicate_artifact", json!({ "id": id }));
    let copy_id = copy["id"].as_str().expect("id da cópia").to_string();
    patch(&world, &argo, &id, "Depois", "Só no original", None);
    assert!(frame_html(&world, &argo, &copy_id).contains("Depois"), "a cópia não acompanha o original");

    ok(&world, &argo, "restore_artifact_version", json!({ "id": id, "versionId": original }));
    assert_eq!(frame_html(&world, &argo, &id), SKELETON, "restaurar volta o que aparece");

    let body = SKELETON.replace("Antes", "Editado pelo corpo");
    ok(&world, &argo, "update_artifact", json!({ "id": id, "body": body }));
    assert!(frame_html(&world, &argo, &id).contains("Editado pelo corpo"), "editar o corpo vale");
}
