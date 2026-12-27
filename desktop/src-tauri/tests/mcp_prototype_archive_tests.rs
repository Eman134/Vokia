use std::io::Write;
use std::path::Path;

use serde_json::{json, Value};

use super::backlog_tests::{world, Caller, World};
use crate::commands::artifacts::read_import_file;
use crate::i18n::Locale;

const PNG: &str = "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";
const SVG: &str = "data:image/svg+xml;utf8,<svg xmlns='http://www.w3.org/2000/svg'/>";

// Falhas cobertas: perder tela, componente, asset, posição ou comentário na ida e volta; nomes que viram o mesmo arquivo
// se sobrescrevendo; importar por cima do original; preview que não abre sozinho; zip de outra coisa, sem manifesto,
// com tela faltando, com id repetido ou que descompacta além do teto virando artefato; e caminho "../" sendo seguido.

fn ok(world: &World, who: &Caller, name: &str, arguments: Value) -> Value {
    let outcome = world.command(who, name, arguments);
    assert!(!outcome.is_error, "{name}: {}", outcome.text);
    serde_json::from_str(&outcome.text).expect("resposta em JSON")
}

fn frame(id: &str, title: &str, x: i64, html: &str) -> Value {
    json!({ "id": id, "title": title, "width": 390, "height": 844, "x": x, "y": 12, "revision": 4, "device": "custom", "html": html })
}

fn sample_body() -> Value {
    json!({
        "schemaVersion": 2,
        "tokens": { "radius": 7, "gap": 9, "theme": "dark", "font": "serif" },
        "frames": [
            frame("frame-main", "Entrada", 0, "<main><img src=\"asset:logo.png\"><button data-go-to=\"frame-fim\">Olá ação</button></main>"),
            frame("frame-fim", "Fim", 500, "<main><v-component name=\"Tab Bar\" active=\"home\">Olá <b>ação</b></v-component><V-Component name=\"Tab_Bar\"/><v-component name=\"Sumiu\"/></main>"),
            frame("frame-design", "Design", 1000, "<style data-design-tokens>:root{--p-accent:#123456}</style>"),
        ],
        "comments": [{ "id": "c1", "frameId": "frame-fim", "selector": "main", "text": "Rever", "author": "user", "createdAt": 5, "resolved": false }],
        "assets": { "logo.png": PNG, "icone.svg": SVG },
        "components": { "Tab Bar": "<nav data-ativo=\"{{active}}\" title=\"{{ falta }}\">{{slot}}<v-component name=\"Tab_Bar\"/></nav>", "Tab_Bar": "<i>dois</i>" },
    })
}

fn document_of(world: &World, who: &Caller, id: &str) -> Value {
    let artifact = ok(world, who, "get_artifact", json!({ "id": id }));
    let body = artifact["body"].as_str().or_else(|| artifact["document"]["body"].as_str()).expect("corpo do protótipo");
    serde_json::from_str(body).expect("corpo em JSON")
}

fn write_zip(path: &Path, entries: &[(&str, &[u8])]) {
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).expect("zip de teste"));
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    for (name, content) in entries {
        zip.start_file(*name, options).expect("entrada");
        zip.write_all(content).expect("conteúdo");
    }
    zip.finish().expect("fim do zip");
}

fn manifest(format: &str, frames: Value, files: Value) -> Vec<u8> {
    json!({ "format": format, "version": 1, "title": "X", "files": { "frames": files }, "prototype": { "frames": frames } }).to_string().into_bytes()
}

#[test]
fn zip_leva_o_prototipo_inteiro_e_volta_como_artefato_novo_em_outro_projeto() {
    let world = world();
    let argo = world.leader(world.project_in_dir("zip_origem"));
    let body = sample_body();
    let created = ok(&world, &argo, "create_artifact", json!({ "kind": "prototipo", "title": "Loja", "summary": "Resumo", "tags": ["app"], "body": body.to_string() }));
    let id = created["id"].as_str().expect("id");

    let path = world.dir.join("saida").join("loja.zip");
    let exported = ok(&world, &argo, "prototype_export_zip", json!({ "id": id, "path": path.display().to_string() }));
    let files: Vec<&str> = exported["files"].as_array().expect("arquivos").iter().filter_map(Value::as_str).collect();
    for expected in ["prototype.json", "frames/frame-main.html", "frames/frame-fim.html", "assets/logo.png", "assets/icone.svg", "components/Tab_Bar.html", "components/Tab_Bar-2.html", "preview/index.html", "preview/frame-main.html"] {
        assert!(files.contains(&expected), "{expected} deveria estar no zip: {files:?}");
    }
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).expect("zip gravado")).expect("zip válido");
    let preview = std::io::read_to_string(archive.by_name("preview/frame-main.html").expect("preview")).expect("texto");
    assert!(preview.contains("iVBORw0KGgo") && preview.contains("--p-accent:#123456"), "o preview abre sozinho, com asset e tokens");

    let composed = std::io::read_to_string(archive.by_name("preview/frame-fim.html").expect("preview")).expect("texto");
    let expanded = "<nav data-ativo=\"home\" title=\"\">Olá <b>ação</b><i>dois</i></nav><i>dois</i><v-component name=\"Sumiu\"/>";
    assert!(composed.contains(expanded), "a tela exportada mostra os componentes como no canvas: {composed}");
    let manifest: Value = serde_json::from_reader(archive.by_name("prototype.json").expect("manifesto")).expect("manifesto em JSON");
    assert_eq!(manifest["kind"], "prototipo", "o manifesto diz que artefato o zip guarda");
    let picked = read_import_file(Locale::PtBr, &path).expect("o importador único reconhece o zip");
    assert_eq!((picked.text.as_str(), picked.prototype.map(|found| found.title)), ("", Some("Loja".to_string())));

    let other = world.leader(world.project_at("zip_destino", &world.dir.join("saida").to_string_lossy()));
    let imported = ok(&world, &other, "prototype_import_zip", json!({ "path": path.display().to_string() }));
    let beside = ok(&world, &argo, "prototype_import_zip", json!({ "path": path.display().to_string() }));
    assert_ne!(beside["id"], created["id"], "importar no projeto de origem não toca o original");
    assert_eq!((imported["title"].as_str(), imported["summary"].as_str(), &imported["tags"]), (Some("Loja"), Some("Resumo"), &json!(["app"])));
    let restored = document_of(&world, &other, imported["id"].as_str().expect("id importado"));
    for field in ["tokens", "assets", "components", "comments"] {
        assert_eq!(restored[field], body[field], "{field} deveria voltar igual");
    }
    let screens = |document: &Value| -> Vec<Value> {
        let pick = |f: &Value| json!([f["id"], f["title"], f["html"], f["x"], f["y"], f["width"], f["height"], f["revision"]]);
        document["frames"].as_array().expect("frames").iter().map(pick).collect()
    };
    assert_eq!(screens(&restored), screens(&body));
}

#[test]
fn zip_sem_frame_design_importa_sem_injetar_tela_extra() {
    let world = world();
    let project = world.project_in_dir("zip_sem_design");
    let argo = world.leader(project);
    let html = "<main><script>document.body.dataset.ok='1'</script></main>";
    let proto_manifest = json!({
        "format": "vokia-prototype",
        "version": 1,
        "kind": "prototipo",
        "title": "Legado",
        "files": { "frames": { "frame-main": "frames/frame-main.html" } },
        "prototype": {
            "schemaVersion": 2,
            "tokens": { "radius": 10, "gap": 14, "theme": "dark", "font": "system" },
            "frames": [{ "id": "frame-main", "title": "Catálogo", "width": 800, "height": 600, "x": 0, "y": 0, "revision": 1 }]
        }
    });
    let path = world.dir.join("legado.zip");
    write_zip(&path, &[("prototype.json", proto_manifest.to_string().as_bytes()), ("frames/frame-main.html", html.as_bytes())]);

    let imported = ok(&world, &argo, "prototype_import_zip", json!({ "path": path.display().to_string() }));
    let restored = document_of(&world, &argo, imported["id"].as_str().expect("id importado"));
    let frames = restored["frames"].as_array().expect("frames");
    assert_eq!(frames.len(), 1, "não deveria injetar frame-design: {frames:?}");
    assert_eq!(frames[0]["id"], "frame-main");
    assert_eq!(frames[0]["html"], html);
    assert!(imported["filePath"].as_str().is_some(), "importação deve espelhar arquivos do protótipo no disco");
}

#[test]
fn zip_invalido_e_recusado_sem_criar_artefato() {
    let world = world();
    let project = world.project_in_dir("zip_invalido");
    let argo = world.leader(project);
    let main = json!([{ "id": "a", "title": "A" }]);
    let twice = json!([{ "id": "a", "title": "A" }, { "id": "a", "title": "B" }]);
    let bomb = vec![b' '; 17 * 1024 * 1024];
    let secret = world.dir.join("segredo.html");
    std::fs::write(&secret, "segredo").expect("arquivo fora do zip");

    let other_kind = json!({ "format": "vokia-prototype", "version": 1, "kind": "documento", "title": "X", "files": {}, "prototype": { "frames": main.clone() } });
    let cases: [(&str, Vec<(&str, Vec<u8>)>); 7] = [
        ("outro-tipo", vec![("prototype.json", other_kind.to_string().into_bytes())]),
        ("sem-manifesto", vec![("frames/a.html", b"<p>a</p>".to_vec())]),
        ("outro-formato", vec![("prototype.json", manifest("outra-coisa", main.clone(), json!({})))]),
        ("sem-tela", vec![("prototype.json", manifest("vokia-prototype", main.clone(), json!({ "a": "frames/a.html" })))]),
        ("id-repetido", vec![("prototype.json", manifest("vokia-prototype", twice, json!({})))]),
        ("bomba", vec![("prototype.json", manifest("vokia-prototype", main.clone(), json!({ "a": "a.html" }))), ("a.html", bomb)]),
        ("fora-do-zip", vec![("prototype.json", manifest("vokia-prototype", main, json!({ "a": "../segredo.html" })))]),
    ];
    for (name, entries) in &cases {
        let path = world.dir.join(format!("{name}.zip"));
        let borrowed: Vec<(&str, &[u8])> = entries.iter().map(|(entry, content)| (*entry, content.as_slice())).collect();
        write_zip(&path, &borrowed);
        let outcome = world.command(&argo, "prototype_import_zip", json!({ "path": path.display().to_string() }));
        assert!(outcome.is_error, "{name} deveria ser recusado: {}", outcome.text);
        if ["sem-manifesto", "outro-formato", "outro-tipo"].contains(name) {
            assert!(read_import_file(Locale::PtBr, &path).is_err(), "{name} não é um protótipo para o importador");
        }
    }
    let text = world.dir.join("texto.zip");
    std::fs::write(&text, "não é zip").expect("arquivo de texto");
    assert!(world.command(&argo, "prototype_import_zip", json!({ "path": text.display().to_string() })).is_error);
    let listed = ok(&world, &argo, "list_artifacts", json!({}));
    assert_eq!(listed.as_array().map(Vec::len), Some(0), "nada deveria ter sido criado: {listed}");
}
