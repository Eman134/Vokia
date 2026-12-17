use std::sync::{Arc, Mutex};

use serde_json::{json, Value};
use tauri::Listener;

use super::backlog_tests::{world, Caller, World};
use crate::events::EVENT_NAME;

const SKELETON: &str = "<!DOCTYPE html><html><head><style>.hero{padding:8px}</style></head><body><main><h1 class=\"hero\">Antes</h1><p>Um</p><p>Um</p></main></body></html>";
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
    let project = world.project("proto_assets");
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
    assert_eq!(exported["files"].as_array().map(Vec::len), Some(2), "index + frame");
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
