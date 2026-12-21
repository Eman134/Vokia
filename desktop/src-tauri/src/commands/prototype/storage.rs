use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use super::model::PrototypeDocument;

const MANIFEST_FILE: &str = "prototype.json";
const FRAMES_DIR: &str = "frames";
const COMPONENTS_DIR: &str = "components";

fn safe_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() { "item".to_string() } else { trimmed.to_string() }
}

pub(super) fn prototype_dir(app: &AppHandle, project_id: i64, id: &str) -> Result<PathBuf, String> {
    let data_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(data_dir
        .join("artifacts")
        .join(project_id.to_string())
        .join(safe_segment(id)))
}

// Grava o protótipo como arquivos reais em artifacts/<project_id>/<prototipo_id>/:
// prototype.json (metadados/tokens/posições), frames/*.html e components/*.html.
pub(super) fn write_prototype_files(
    app: &AppHandle,
    project_id: i64,
    id: &str,
    proto: &PrototypeDocument,
) -> Result<PathBuf, String> {
    let dir = prototype_dir(app, project_id, id)?;
    let frames_dir = dir.join(FRAMES_DIR);
    fs::create_dir_all(&frames_dir).map_err(|e| e.to_string())?;

    let mut disk_proto = proto.clone();
    for frame in &mut disk_proto.frames {
        let html = frame.html.take().unwrap_or_default();
        let file_name = format!("{}.html", safe_segment(&frame.id));
        fs::write(frames_dir.join(file_name), html.as_bytes()).map_err(|e| e.to_string())?;
    }

    if !disk_proto.components.is_empty() {
        let components_dir = dir.join(COMPONENTS_DIR);
        fs::create_dir_all(&components_dir).map_err(|e| e.to_string())?;
        for (name, html) in &disk_proto.components {
            let file_name = format!("{}.html", safe_segment(name));
            fs::write(components_dir.join(file_name), html.as_bytes()).map_err(|e| e.to_string())?;
        }
        disk_proto.components.clear();
    }

    let manifest_path = dir.join(MANIFEST_FILE);
    let manifest_json = serde_json::to_string_pretty(&disk_proto).map_err(|e| e.to_string())?;
    fs::write(&manifest_path, manifest_json.as_bytes()).map_err(|e| e.to_string())?;
    let _ = app.asset_protocol_scope().allow_directory(&dir, true);
    Ok(manifest_path)
}

// Hidrata frames/*.html e components/*.html a partir do prototype.json local.
// Se o arquivo local não existir ou estiver corrompido, devolve None para usar fallback do banco.
pub(super) fn read_prototype_files(manifest_path: &Path) -> Option<PrototypeDocument> {
    let raw = fs::read_to_string(manifest_path).ok()?;
    let mut proto: PrototypeDocument = serde_json::from_str(&raw).ok()?;
    let dir = manifest_path.parent()?;
    let frames_dir = dir.join(FRAMES_DIR);
    for frame in &mut proto.frames {
        if frame.html.is_none() {
            let file_path = frames_dir.join(format!("{}.html", safe_segment(&frame.id)));
            if let Ok(html) = fs::read_to_string(file_path) {
                frame.html = Some(html);
            }
        }
    }
    let components_dir = dir.join(COMPONENTS_DIR);
    if components_dir.is_dir() {
        let mut components = BTreeMap::new();
        if let Ok(entries) = fs::read_dir(components_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("html") {
                    continue;
                }
                if let (Some(stem), Ok(html)) = (path.file_stem().and_then(|s| s.to_str()), fs::read_to_string(&path)) {
                    components.insert(stem.to_string(), html);
                }
            }
        }
        proto.components = components;
    }
    Some(proto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::prototype::model::PrototypeFrame;

    #[test]
    fn roundtrip_de_frames_e_componentes_em_disco() {
        let dir = std::env::temp_dir().join(format!("vokia-proto-storage-test-{}", std::process::id()));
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
            components: BTreeMap::new(),
        };
        let manifest_path = dir.join(MANIFEST_FILE);
        fs::write(&manifest_path, serde_json::to_string_pretty(&proto).unwrap()).unwrap();
        fs::write(frames_dir.join("frame-main.html"), "<html><body><v-component name=\"TabBar\"></v-component></body></html>").unwrap();
        fs::write(components_dir.join("TabBar.html"), "<nav>TabBar</nav>").unwrap();

        let loaded = read_prototype_files(&manifest_path).expect("deveria ler do disco");
        assert_eq!(loaded.frames[0].html.as_deref(), Some("<html><body><v-component name=\"TabBar\"></v-component></body></html>"));
        assert_eq!(loaded.components.get("TabBar").map(String::as_str), Some("<nav>TabBar</nav>"));

        let _ = fs::remove_dir_all(&dir);
    }
}
