use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{ArtifactDocument, ArtifactDocumentPatch, Db, DbState};

use super::artifacts::notify_artifacts_changed;

const KIND_PROTOTYPE: &str = "prototipo";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeTokens {
    #[serde(default = "default_radius")]
    pub radius: i32,
    #[serde(default = "default_gap")]
    pub gap: i32,
    #[serde(default = "default_theme")]
    pub theme: String,
}

fn default_radius() -> i32 {
    10
}
fn default_gap() -> i32 {
    14
}
fn default_theme() -> String {
    "light".to_string()
}

impl Default for PrototypeTokens {
    fn default() -> Self {
        Self {
            radius: default_radius(),
            gap: default_gap(),
            theme: default_theme(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeNode {
    #[serde(default = "default_node_type", rename = "type")]
    pub node_type: String,
    pub tag: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default)]
    pub style: BTreeMap<String, String>,
    #[serde(default)]
    pub children: Vec<String>,
}

fn default_node_type() -> String {
    "element".to_string()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeFrame {
    pub id: String,
    pub title: String,
    #[serde(default = "default_width")]
    pub width: i32,
    #[serde(default = "default_height")]
    pub height: i32,
    #[serde(default)]
    pub x: i32,
    #[serde(default)]
    pub y: i32,
    #[serde(default = "default_revision")]
    pub revision: i64,
    #[serde(default)]
    pub root_ids: Vec<String>,
    #[serde(default)]
    pub nodes: BTreeMap<String, PrototypeNode>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub html: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
}

fn default_width() -> i32 {
    460
}
fn default_height() -> i32 {
    360
}
fn default_revision() -> i64 {
    1
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeDocument {
    #[serde(default = "default_schema_version")]
    pub schema_version: i32,
    #[serde(default)]
    pub tokens: PrototypeTokens,
    #[serde(default)]
    pub frames: Vec<PrototypeFrame>,
}

fn default_schema_version() -> i32 {
    1
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeReadLayersArgs {
    pub project_id: i64,
    pub id: String,
    #[serde(default)]
    pub frame_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeReadResult {
    pub id: String,
    pub title: String,
    pub updated_at: i64,
    pub tree: String,
    pub document: PrototypeDocument,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeFindLayersArgs {
    pub project_id: i64,
    pub id: String,
    #[serde(default)]
    pub frame_id: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub tag: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeLayerMatch {
    pub frame_id: String,
    pub layer_id: String,
    pub tag: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeLayerOp {
    pub op: String,
    #[serde(default)]
    pub layer_id: Option<String>,
    #[serde(default)]
    pub parent_id: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub styles: Option<BTreeMap<String, String>>,
    #[serde(default)]
    pub node: Option<PrototypeNode>,
    #[serde(default)]
    pub tokens: Option<PrototypeTokens>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeEditLayersArgs {
    pub project_id: i64,
    pub id: String,
    pub frame_id: String,
    pub operations: Vec<PrototypeLayerOp>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub label: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypePutFrameArgs {
    pub project_id: i64,
    pub id: String,
    pub frame_id: String,
    pub title: String,
    #[serde(default)]
    pub width: Option<i32>,
    #[serde(default)]
    pub height: Option<i32>,
    #[serde(default)]
    pub x: Option<i32>,
    #[serde(default)]
    pub y: Option<i32>,
    #[serde(default)]
    pub html: Option<String>,
    #[serde(default)]
    pub device: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeDeleteFrameArgs {
    pub project_id: i64,
    pub id: String,
    pub frame_id: String,
}

fn load_prototype(db: &Db, project_id: i64, id: &str) -> Result<(ArtifactDocument, PrototypeDocument), String> {
    let artifact = db.get_artifact(project_id, id).map_err(|e| e.to_string())?;
    let crate::db::ArtifactDetail::Document(doc) = artifact else {
        return Err(format!("Artefato '{id}' não é um protótipo."));
    };
    if doc.kind != KIND_PROTOTYPE {
        return Err(format!("Artefato '{id}' é do tipo '{}', esperado '{KIND_PROTOTYPE}'.", doc.kind));
    }
    let proto: PrototypeDocument = serde_json::from_str(&doc.body)
        .map_err(|err| format!("JSON do protótipo '{id}' inválido: {err}"))?;
    Ok((doc, proto))
}

fn format_node_tree(
    frame: &PrototypeFrame,
    node_id: &str,
    depth: usize,
    out: &mut Vec<String>,
) {
    let Some(node) = frame.nodes.get(node_id) else {
        return;
    };
    let indent = "  ".repeat(depth);
    let text_part = node
        .text
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!(" \"{s}\""))
        .unwrap_or_default();
    out.push(format!("{indent}- #{node_id} <{}> ({}){text_part}", node.tag, node.name));
    for child in &node.children {
        format_node_tree(frame, child, depth + 1, out);
    }
}

fn build_tree_summary(proto: &PrototypeDocument, frame_filter: Option<&str>) -> String {
    let mut lines = Vec::new();
    for frame in &proto.frames {
        if let Some(target) = frame_filter {
            if frame.id != target {
                continue;
            }
        }
        lines.push(format!(
            "Frame #{} \"{}\" ({}x{}, rev {})",
            frame.id, frame.title, frame.width, frame.height, frame.revision
        ));
        for root_id in &frame.root_ids {
            format_node_tree(frame, root_id, 1, &mut lines);
        }
    }
    lines.join("\n")
}

fn apply_operation(proto: &mut PrototypeDocument, frame_id: &str, op: &PrototypeLayerOp) -> Result<(), String> {
    if op.op == "set_tokens" {
        let tokens = op.tokens.clone().ok_or("Operação 'set_tokens' exige 'tokens'.")?;
        proto.tokens = tokens;
        return Ok(());
    }
    let frame = proto
        .frames
        .iter_mut()
        .find(|f| f.id == frame_id)
        .ok_or_else(|| format!("Frame '{frame_id}' não encontrado."))?;

    match op.op.as_str() {
        "set_text" => {
            let lid = op.layer_id.as_deref().ok_or("Operação 'set_text' exige 'layerId'.")?;
            let node = frame.nodes.get_mut(lid).ok_or_else(|| format!("Camada '{lid}' não encontrada."))?;
            node.text = op.text.clone();
        }
        "set_styles" => {
            let lid = op.layer_id.as_deref().ok_or("Operação 'set_styles' exige 'layerId'.")?;
            let styles = op.styles.as_ref().ok_or("Operação 'set_styles' exige 'styles'.")?;
            let node = frame.nodes.get_mut(lid).ok_or_else(|| format!("Camada '{lid}' não encontrada."))?;
            for (k, v) in styles {
                if v.trim().is_empty() {
                    node.style.remove(k);
                } else {
                    node.style.insert(k.clone(), v.clone());
                }
            }
        }
        "insert_layer" => {
            let lid = op.layer_id.as_deref().ok_or("Operação 'insert_layer' exige 'layerId'.")?;
            let node = op.node.clone().ok_or("Operação 'insert_layer' exige 'node'.")?;
            frame.nodes.insert(lid.to_string(), node);
            if let Some(pid) = op.parent_id.as_deref() {
                let parent = frame.nodes.get_mut(pid).ok_or_else(|| format!("Pai '{pid}' não encontrado."))?;
                if !parent.children.iter().any(|c| c == lid) {
                    parent.children.push(lid.to_string());
                }
            } else if !frame.root_ids.iter().any(|r| r == lid) {
                frame.root_ids.push(lid.to_string());
            }
        }
        "delete_layer" => {
            let lid = op.layer_id.as_deref().ok_or("Operação 'delete_layer' exige 'layerId'.")?;
            if frame.nodes.remove(lid).is_none() {
                return Err(format!("Camada '{lid}' não encontrada."));
            }
            frame.root_ids.retain(|r| r != lid);
            for node in frame.nodes.values_mut() {
                node.children.retain(|c| c != lid);
            }
        }
        other => return Err(format!("Operação de protótipo desconhecida: '{other}'.")),
    }
    frame.revision += 1;
    Ok(())
}

pub(crate) fn prototype_read_layers_exec(
    app: &AppHandle,
    args: PrototypeReadLayersArgs,
) -> Result<PrototypeReadResult, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (doc, proto) = load_prototype(db, args.project_id, &args.id)?;
    let tree = build_tree_summary(&proto, args.frame_id.as_deref());
    Ok(PrototypeReadResult {
        id: doc.id,
        title: doc.title,
        updated_at: doc.updated_at,
        tree,
        document: proto,
    })
}

pub(crate) fn prototype_find_layers_exec(
    app: &AppHandle,
    args: PrototypeFindLayersArgs,
) -> Result<Vec<PrototypeLayerMatch>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, proto) = load_prototype(db, args.project_id, &args.id)?;
    let q_text = args.text.as_deref().map(str::to_lowercase);
    let q_name = args.name.as_deref().map(str::to_lowercase);
    let q_tag = args.tag.as_deref().map(str::to_lowercase);
    let mut matches = Vec::new();
    for frame in &proto.frames {
        if let Some(fid) = args.frame_id.as_deref() {
            if frame.id != fid {
                continue;
            }
        }
        for (layer_id, node) in &frame.nodes {
            if let Some(ref qt) = q_text {
                if !node.text.as_deref().unwrap_or("").to_lowercase().contains(qt) {
                    continue;
                }
            }
            if let Some(ref qn) = q_name {
                if !node.name.to_lowercase().contains(qn) && !layer_id.to_lowercase().contains(qn) {
                    continue;
                }
            }
            if let Some(ref qtag) = q_tag {
                if node.tag.to_lowercase() != *qtag {
                    continue;
                }
            }
            matches.push(PrototypeLayerMatch {
                frame_id: frame.id.clone(),
                layer_id: layer_id.clone(),
                tag: node.tag.clone(),
                name: node.name.clone(),
                text: node.text.clone(),
            });
        }
    }
    Ok(matches)
}

pub(crate) fn prototype_edit_layers_exec(
    app: &AppHandle,
    args: PrototypeEditLayersArgs,
) -> Result<ArtifactDocument, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, mut proto) = load_prototype(db, args.project_id, &args.id)?;
    let _ = db.save_artifact_version(
        args.project_id,
        &args.id,
        args.label.as_deref().or(Some("Antes do patch de protótipo")),
        args.author.as_deref(),
    );
    for op in &args.operations {
        apply_operation(&mut proto, &args.frame_id, op)?;
    }
    let body = serde_json::to_string(&proto).map_err(|e| e.to_string())?;
    let updated = db
        .update_artifact_document(
            args.project_id,
            &args.id,
            ArtifactDocumentPatch {
                body: Some(body),
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
    notify_artifacts_changed(app, args.project_id);
    Ok(updated)
}

pub(crate) fn prototype_put_frame_exec(
    app: &AppHandle,
    args: PrototypePutFrameArgs,
) -> Result<ArtifactDocument, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, mut proto) = load_prototype(db, args.project_id, &args.id)?;
    if let Some(frame) = proto.frames.iter_mut().find(|f| f.id == args.frame_id) {
        frame.title = args.title;
        if let Some(w) = args.width {
            frame.width = w;
        }
        if let Some(h) = args.height {
            frame.height = h;
        }
        if let Some(x) = args.x {
            frame.x = x;
        }
        if let Some(y) = args.y {
            frame.y = y;
        }
        if let Some(html) = args.html {
            frame.html = Some(html);
        }
        if let Some(device) = args.device {
            frame.device = Some(device);
        }
        frame.revision += 1;
    } else {
        proto.frames.push(PrototypeFrame {
            id: args.frame_id,
            title: args.title,
            width: args.width.unwrap_or_else(default_width),
            height: args.height.unwrap_or_else(default_height),
            x: args.x.unwrap_or(0),
            y: args.y.unwrap_or(0),
            revision: 1,
            root_ids: Vec::new(),
            nodes: BTreeMap::new(),
            html: args.html,
            device: args.device,
        });
    }
    let body = serde_json::to_string(&proto).map_err(|e| e.to_string())?;
    let updated = db
        .update_artifact_document(
            args.project_id,
            &args.id,
            ArtifactDocumentPatch {
                body: Some(body),
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
    notify_artifacts_changed(app, args.project_id);
    Ok(updated)
}

#[tauri::command]
pub fn prototype_read_layers(
    app: AppHandle,
    project_id: i64,
    id: String,
    frame_id: Option<String>,
) -> Result<PrototypeReadResult, String> {
    prototype_read_layers_exec(&app, PrototypeReadLayersArgs { project_id, id, frame_id })
}

#[tauri::command]
pub fn prototype_find_layers(
    app: AppHandle,
    project_id: i64,
    id: String,
    frame_id: Option<String>,
    text: Option<String>,
    name: Option<String>,
    tag: Option<String>,
) -> Result<Vec<PrototypeLayerMatch>, String> {
    prototype_find_layers_exec(&app, PrototypeFindLayersArgs { project_id, id, frame_id, text, name, tag })
}

#[tauri::command]
pub fn prototype_edit_layers(
    app: AppHandle,
    project_id: i64,
    id: String,
    frame_id: String,
    operations: Vec<PrototypeLayerOp>,
    author: Option<String>,
    label: Option<String>,
) -> Result<ArtifactDocument, String> {
    prototype_edit_layers_exec(
        &app,
        PrototypeEditLayersArgs { project_id, id, frame_id, operations, author, label },
    )
}

pub(crate) fn prototype_delete_frame_exec(
    app: &AppHandle,
    args: PrototypeDeleteFrameArgs,
) -> Result<ArtifactDocument, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, mut proto) = load_prototype(db, args.project_id, &args.id)?;
    proto.frames.retain(|f| f.id != args.frame_id);
    let body = serde_json::to_string(&proto).map_err(|e| e.to_string())?;
    let updated = db
        .update_artifact_document(
            args.project_id,
            &args.id,
            ArtifactDocumentPatch {
                body: Some(body),
                ..Default::default()
            },
        )
        .map_err(|e| e.to_string())?;
    notify_artifacts_changed(app, args.project_id);
    Ok(updated)
}

#[tauri::command]
pub fn prototype_put_frame(
    app: AppHandle,
    project_id: i64,
    id: String,
    frame_id: String,
    title: String,
    width: Option<i32>,
    height: Option<i32>,
    x: Option<i32>,
    y: Option<i32>,
    html: Option<String>,
    device: Option<String>,
) -> Result<ArtifactDocument, String> {
    prototype_put_frame_exec(
        &app,
        PrototypePutFrameArgs { project_id, id, frame_id, title, width, height, x, y, html, device },
    )
}

#[tauri::command]
pub fn prototype_delete_frame(
    app: AppHandle,
    project_id: i64,
    id: String,
    frame_id: String,
) -> Result<ArtifactDocument, String> {
    prototype_delete_frame_exec(&app, PrototypeDeleteFrameArgs { project_id, id, frame_id })
}
