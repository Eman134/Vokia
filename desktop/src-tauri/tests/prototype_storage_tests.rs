use std::collections::BTreeMap;
use std::fs;
use super::{read_prototype_files, COMPONENTS_DIR, FRAMES_DIR, MANIFEST_FILE};
use crate::commands::prototype::model::PrototypeDocument;
use crate::commands::prototype::model::PrototypeFrame;

#[test]
fn roundtrip_de_frames_e_componentes_em_disco() {
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-proto-storage-test-{}", std::process::id()));
    let frames_dir = dir.join(FRAMES_DIR);
    let components_dir = dir.join(COMPONENTS_DIR);
    fs::create_dir_all(&frames_dir).unwrap();
    fs::create_dir_all(&components_dir).unwrap();

    let proto = PrototypeDocument {
        schema_version: 2,
        tokens: Default::default(),
        frames: vec![PrototypeFrame {
            id: "frame-main".into(),
            title: "Main".into(),
            width: 390,
            height: 844,
            x: 0,
            y: 0,
            revision: 1,
            root_ids: vec![],
            nodes: BTreeMap::new(),
            html: None,
            device: Some("mobile".into()),
        }],
        comments: vec![],
        assets: BTreeMap::new(),
        components: BTreeMap::from([("Barra de Abas".to_string(), String::new())]),
    };
    let manifest_path = dir.join(MANIFEST_FILE);
    fs::write(&manifest_path, serde_json::to_string_pretty(&proto).unwrap()).unwrap();
    fs::write(frames_dir.join("frame-main.html"), "<html><body><v-component name=\"TabBar\"></v-component></body></html>").unwrap();
    fs::write(components_dir.join("Barra_de_Abas.html"), "<nav>TabBar</nav>").unwrap();

    let loaded = read_prototype_files(&manifest_path).expect("deveria ler do disco");
    assert_eq!(loaded.frames[0].html.as_deref(), Some("<html><body><v-component name=\"TabBar\"></v-component></body></html>"));
    assert_eq!(loaded.components.get("Barra de Abas").map(String::as_str), Some("<nav>TabBar</nav>"));

    let _ = fs::remove_dir_all(&dir);
}
