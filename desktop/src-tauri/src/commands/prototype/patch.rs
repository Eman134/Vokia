use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{format, locale_from_app, Locale};

use super::history::{snapshot_before_write, writer_id, UNDO_WRITER};
use super::lint::{ensure_frame_size, lint_frame_html};
use super::model::{load_prototype, prototype_from_body, save_prototype, PrototypeWrite};

const BODY_CLOSE: &str = "</body>";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypePatchOp {
    pub op: String,
    #[serde(default)]
    pub find: Option<String>,
    #[serde(default)]
    pub html: Option<String>,
    #[serde(default)]
    pub all: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypePatchFrameArgs {
    pub project_id: i64,
    pub id: String,
    pub frame_id: String,
    pub operations: Vec<PrototypePatchOp>,
    #[serde(default)]
    pub focus: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypePatchResult {
    pub id: String,
    pub frame_id: String,
    pub revision: i64,
    pub bytes: usize,
    pub warnings: Vec<String>,
    pub updated_at: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeUndoTurnArgs {
    pub project_id: i64,
    pub id: String,
    #[serde(default)]
    pub agent: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeUndoResult {
    pub id: String,
    pub restored_version_id: i64,
    pub label: String,
}

enum PatchKind {
    Replace,
    InsertBefore,
    InsertAfter,
    Remove,
    Append,
}

impl PatchKind {
    fn parse(locale: Locale, op: &str) -> Result<Self, String> {
        match op {
            "replace" => Ok(Self::Replace),
            "insert_before" => Ok(Self::InsertBefore),
            "insert_after" => Ok(Self::InsertAfter),
            "remove" => Ok(Self::Remove),
            "append" => Ok(Self::Append),
            other => Err(format(locale, "prototype.errors.unknownOp", &[("op", other)])),
        }
    }
}

fn required<'a>(locale: Locale, op: &PrototypePatchOp, field: &'a str, value: Option<&'a str>) -> Result<&'a str, String> {
    value.ok_or_else(|| format(locale, "prototype.errors.opMissingField", &[("op", &op.op), ("field", field)]))
}

// Âncora precisa existir e, sem `all`, ser única: um trecho ambíguo editaria o lugar errado.
fn locate(locale: Locale, html: &str, find: &str, all: bool) -> Result<(), String> {
    let count = html.matches(find).count();
    if count == 0 {
        return Err(format(locale, "prototype.errors.findNotFound", &[("find", find)]));
    }
    if count > 1 && !all {
        return Err(format(locale, "prototype.errors.findAmbiguous", &[("find", find), ("count", &count.to_string())]));
    }
    Ok(())
}

fn rewrite(html: &str, find: &str, with: &str, all: bool) -> String {
    if all { html.replace(find, with) } else { html.replacen(find, with, 1) }
}

fn append(html: &str, piece: &str) -> String {
    match html.to_ascii_lowercase().rfind(BODY_CLOSE) {
        Some(pos) => format!("{}{piece}\n{}", &html[..pos], &html[pos..]),
        None => format!("{html}{piece}"),
    }
}

fn apply_patch(locale: Locale, html: &str, op: &PrototypePatchOp) -> Result<String, String> {
    let kind = PatchKind::parse(locale, &op.op)?;
    if let PatchKind::Append = kind {
        return Ok(append(html, required(locale, op, "html", op.html.as_deref())?));
    }
    let find = required(locale, op, "find", op.find.as_deref())?;
    locate(locale, html, find, op.all)?;
    let piece = op.html.as_deref().unwrap_or_default();
    let next = match kind {
        PatchKind::Replace => rewrite(html, find, required(locale, op, "html", op.html.as_deref())?, op.all),
        PatchKind::InsertBefore => rewrite(html, find, &format!("{piece}{find}"), op.all),
        PatchKind::InsertAfter => rewrite(html, find, &format!("{find}{piece}"), op.all),
        PatchKind::Remove => rewrite(html, find, "", op.all),
        PatchKind::Append => unreachable!("append tratado acima"),
    };
    Ok(next)
}

pub(crate) fn prototype_patch_frame_exec(app: &AppHandle, args: PrototypePatchFrameArgs) -> Result<PrototypePatchResult, String> {
    let locale = locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, mut proto) = load_prototype(db, locale, args.project_id, &args.id)?;
    let frame_ids = proto.frame_ids();
    let frame = proto.frame_mut(locale, &args.frame_id)?;
    let mut html = frame.html.clone().unwrap_or_default();
    for op in &args.operations {
        html = apply_patch(locale, &html, op)?;
    }
    ensure_frame_size(locale, &args.frame_id, &html)?;
    let warnings = lint_frame_html(locale, &html, &frame_ids);
    let bytes = html.len();
    frame.html = Some(html);
    frame.revision += 1;
    let revision = frame.revision;
    snapshot_before_write(app, db, args.project_id, &args.id, args.author.as_deref());
    let write = PrototypeWrite {
        frame_id: Some(&args.frame_id),
        author: args.author.as_deref(),
        focus: args.focus.as_deref(),
        ..PrototypeWrite::new(args.project_id, &args.id)
    };
    let updated = save_prototype(app, db, write, &proto)?;
    Ok(PrototypePatchResult { id: args.id, frame_id: args.frame_id, revision, bytes, warnings, updated_at: updated.updated_at })
}

pub(crate) fn prototype_undo_turn_exec(app: &AppHandle, args: PrototypeUndoTurnArgs) -> Result<PrototypeUndoResult, String> {
    let locale = locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    load_prototype(db, locale, args.project_id, &args.id)?;
    let agent = writer_id(app, &args.agent.unwrap_or_default());
    let versions = db.list_artifact_versions(args.project_id, &args.id).map_err(|e| e.to_string())?;
    let target = versions
        .into_iter()
        // Versões antigas guardam o nome de exibição no lugar do id.
        .find(|version| version.author.as_deref().is_some_and(|author| writer_id(app, author) == agent))
        .ok_or_else(|| format(locale, "prototype.errors.noTurnToUndo", &[("agent", &agent)]))?;
    let label = format(locale, "prototype.history.beforeUndo", &[("agent", &agent)]);
    db.save_artifact_version(args.project_id, &args.id, Some(&label), Some(UNDO_WRITER)).map_err(|e| e.to_string())?;
    let restored = db.restore_artifact_version(args.project_id, &args.id, target.id).map_err(|e| e.to_string())?;
    let proto = prototype_from_body(locale, &args.id, &restored)?;
    let write = PrototypeWrite { author: Some(UNDO_WRITER), ..PrototypeWrite::new(args.project_id, &args.id) };
    save_prototype(app, db, write, &proto)?;
    Ok(PrototypeUndoResult { id: args.id, restored_version_id: target.id, label: target.label })
}
