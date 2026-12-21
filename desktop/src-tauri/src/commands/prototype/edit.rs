use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{ArtifactDocument, DbState};
use crate::i18n::{format, locale_from_app, Locale};

use super::history::snapshot_before_write;
use super::lint::{ensure_frame_size, lint_frame_html, MAX_FRAMES};
use super::model::{
    default_height, default_width, load_prototype, save_prototype, PrototypeDocument, PrototypeFrame, PrototypeNode,
    PrototypeTokens, PrototypeWrite,
};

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
    #[serde(default)]
    pub focus: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
}

// Mantém os campos do artefato no topo (a tela lê como ArtifactDocument) e soma o retorno para o agente.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeFrameResult {
    #[serde(flatten)]
    pub document: ArtifactDocument,
    pub frame_id: String,
    pub revision: i64,
    pub warnings: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeDeleteFrameArgs {
    pub project_id: i64,
    pub id: String,
    pub frame_id: String,
}

fn missing(locale: Locale, op: &str, field: &str) -> String {
    format(locale, "prototype.errors.opMissingField", &[("op", op), ("field", field)])
}

fn layer_not_found(locale: Locale, layer_id: &str) -> String {
    format(locale, "prototype.errors.layerNotFound", &[("layerId", layer_id)])
}

fn apply_operation(locale: Locale, proto: &mut PrototypeDocument, frame_id: &str, op: &PrototypeLayerOp) -> Result<(), String> {
    if op.op == "set_tokens" {
        proto.tokens = op.tokens.clone().ok_or_else(|| missing(locale, &op.op, "tokens"))?;
        return Ok(());
    }
    let frame = proto.frame_mut(locale, frame_id)?;
    let layer_id = || op.layer_id.as_deref().ok_or_else(|| missing(locale, &op.op, "layerId"));
    match op.op.as_str() {
        "set_text" => {
            let lid = layer_id()?;
            frame.nodes.get_mut(lid).ok_or_else(|| layer_not_found(locale, lid))?.text = op.text.clone();
        }
        "set_styles" => {
            let lid = layer_id()?;
            let styles = op.styles.as_ref().ok_or_else(|| missing(locale, &op.op, "styles"))?;
            let node = frame.nodes.get_mut(lid).ok_or_else(|| layer_not_found(locale, lid))?;
            for (key, value) in styles {
                if value.trim().is_empty() {
                    node.style.remove(key);
                } else {
                    node.style.insert(key.clone(), value.clone());
                }
            }
        }
        "insert_layer" => {
            let lid = layer_id()?;
            let node = op.node.clone().ok_or_else(|| missing(locale, &op.op, "node"))?;
            frame.nodes.insert(lid.to_string(), node);
            if let Some(pid) = op.parent_id.as_deref() {
                let parent = frame.nodes.get_mut(pid).ok_or_else(|| layer_not_found(locale, pid))?;
                if !parent.children.iter().any(|c| c == lid) {
                    parent.children.push(lid.to_string());
                }
            } else if !frame.root_ids.iter().any(|r| r == lid) {
                frame.root_ids.push(lid.to_string());
            }
        }
        "delete_layer" => {
            let lid = layer_id()?;
            frame.nodes.remove(lid).ok_or_else(|| layer_not_found(locale, lid))?;
            frame.root_ids.retain(|r| r != lid);
            for node in frame.nodes.values_mut() {
                node.children.retain(|c| c != lid);
            }
        }
        other => return Err(format(locale, "prototype.errors.unknownOp", &[("op", other)])),
    }
    frame.revision += 1;
    Ok(())
}

pub(crate) fn prototype_edit_layers_exec(app: &AppHandle, args: PrototypeEditLayersArgs) -> Result<ArtifactDocument, String> {
    let locale = locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, mut proto) = load_prototype(db, locale, args.project_id, &args.id)?;
    for op in &args.operations {
        apply_operation(locale, &mut proto, &args.frame_id, op)?;
    }
    match args.label.as_deref() {
        Some(label) => {
            let _ = db.save_artifact_version(args.project_id, &args.id, Some(label), args.author.as_deref());
        }
        None => snapshot_before_write(db, locale, args.project_id, &args.id, args.author.as_deref()),
    }
    let write = PrototypeWrite {
        frame_id: Some(&args.frame_id),
        author: args.author.as_deref(),
        ..PrototypeWrite::new(args.project_id, &args.id)
    };
    save_prototype(app, db, write, &proto)
}

fn apply_frame_fields(frame: &mut PrototypeFrame, args: &PrototypePutFrameArgs) {
    frame.title = args.title.clone();
    frame.width = args.width.unwrap_or(frame.width);
    frame.height = args.height.unwrap_or(frame.height);
    frame.x = args.x.unwrap_or(frame.x);
    frame.y = args.y.unwrap_or(frame.y);
    if let Some(html) = &args.html {
        frame.html = Some(html.clone());
    }
    if let Some(device) = &args.device {
        frame.device = Some(device.clone());
    }
    frame.revision += 1;
}

impl PrototypeFrame {
    fn from_put(args: &PrototypePutFrameArgs, fallback_pos: (i32, i32)) -> Self {
        Self {
            id: args.frame_id.clone(),
            title: args.title.clone(),
            width: args.width.unwrap_or_else(default_width),
            height: args.height.unwrap_or_else(default_height),
            x: args.x.unwrap_or(fallback_pos.0),
            y: args.y.unwrap_or(fallback_pos.1),
            revision: 1,
            root_ids: Vec::new(),
            nodes: BTreeMap::new(),
            html: args.html.clone(),
            device: args.device.clone(),
        }
    }
}

pub(crate) fn prototype_put_frame_exec(app: &AppHandle, args: PrototypePutFrameArgs) -> Result<PrototypeFrameResult, String> {
    let locale = locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, mut proto) = load_prototype(db, locale, args.project_id, &args.id)?;
    if let Some(html) = &args.html {
        if !crate::db::looks_like_html(html) {
            return Err("Um frame de protótipo deve conter HTML/CSS/JS visual, não texto ou Markdown. Para inventário/documentação, use um artefato 'documento'.".to_string());
        }
        ensure_frame_size(locale, &args.frame_id, html)?;
    }
    let frame_count = proto.frames.len();
    match proto.frames.iter_mut().find(|f| f.id == args.frame_id) {
        Some(frame) => apply_frame_fields(frame, &args),
        None if frame_count >= MAX_FRAMES => {
            return Err(format(locale, "prototype.errors.tooManyFrames", &[("limit", &MAX_FRAMES.to_string())]));
        }
        None => {
            let width = args.width.unwrap_or_else(default_width);
            let height = args.height.unwrap_or_else(default_height);
            let fallback_pos = proto.next_free_position(width, height);
            proto.frames.push(PrototypeFrame::from_put(&args, fallback_pos));
        }
    }
    let frame_ids = proto.frame_ids();
    let frame = proto.frame_mut(locale, &args.frame_id)?;
    let warnings = lint_frame_html(locale, frame.html.as_deref().unwrap_or_default(), &frame_ids);
    let revision = frame.revision;
    snapshot_before_write(db, locale, args.project_id, &args.id, args.author.as_deref());
    let write = PrototypeWrite {
        frame_id: Some(&args.frame_id),
        author: args.author.as_deref(),
        focus: args.focus.as_deref(),
        ..PrototypeWrite::new(args.project_id, &args.id)
    };
    let document = save_prototype(app, db, write, &proto)?;
    Ok(PrototypeFrameResult { document, frame_id: args.frame_id, revision, warnings })
}

pub(crate) fn prototype_delete_frame_exec(app: &AppHandle, args: PrototypeDeleteFrameArgs) -> Result<ArtifactDocument, String> {
    let locale = locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, mut proto) = load_prototype(db, locale, args.project_id, &args.id)?;
    proto.frame_mut(locale, &args.frame_id)?;
    proto.frames.retain(|f| f.id != args.frame_id);
    proto.comments.retain(|comment| comment.frame_id != args.frame_id);
    snapshot_before_write(db, locale, args.project_id, &args.id, None);
    save_prototype(app, db, PrototypeWrite::new(args.project_id, &args.id), &proto)
}
