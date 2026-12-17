use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{format, locale_from_app, Locale};
use crate::orchestrator::now_millis;

use super::history::USER_WRITER;
use super::model::{load_prototype, save_prototype, PrototypeComment, PrototypeDocument, PrototypeWrite};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeCommentArgs {
    pub project_id: i64,
    pub id: String,
    pub action: String,
    #[serde(default)]
    pub frame_id: Option<String>,
    #[serde(default)]
    pub selector: Option<String>,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub comment_id: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeCommentsResult {
    pub id: String,
    pub comments: Vec<PrototypeComment>,
}

enum CommentAction {
    Add,
    Resolve,
    Reopen,
    Delete,
}

impl CommentAction {
    fn parse(locale: Locale, action: &str) -> Result<Self, String> {
        match action {
            "add" => Ok(Self::Add),
            "resolve" => Ok(Self::Resolve),
            "reopen" => Ok(Self::Reopen),
            "delete" => Ok(Self::Delete),
            other => Err(format(locale, "prototype.errors.unknownOp", &[("op", other)])),
        }
    }
}

fn next_comment_id(now: u64) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    format!("c{now:x}{:x}", COUNTER.fetch_add(1, Ordering::Relaxed))
}

fn add_comment(locale: Locale, proto: &mut PrototypeDocument, args: &PrototypeCommentArgs) -> Result<String, String> {
    let missing = |field: &str| format(locale, "prototype.errors.opMissingField", &[("op", "add"), ("field", field)]);
    let frame_id = args.frame_id.clone().ok_or_else(|| missing("frameId"))?;
    proto.frame_mut(locale, &frame_id)?;
    let text = args.text.as_deref().map(str::trim).filter(|t| !t.is_empty()).ok_or_else(|| missing("text"))?;
    let now = now_millis().map_err(|e| e.to_string())?;
    proto.comments.push(PrototypeComment {
        id: next_comment_id(now),
        frame_id: frame_id.clone(),
        selector: args.selector.clone().unwrap_or_default(),
        text: text.to_string(),
        author: args.author.clone().unwrap_or_else(|| USER_WRITER.to_string()),
        created_at: now as i64,
        resolved: false,
    });
    Ok(frame_id)
}

fn change_comment(locale: Locale, proto: &mut PrototypeDocument, args: &PrototypeCommentArgs, action: &CommentAction) -> Result<String, String> {
    let comment_id = args
        .comment_id
        .as_deref()
        .ok_or_else(|| format(locale, "prototype.errors.opMissingField", &[("op", &args.action), ("field", "commentId")]))?;
    let index = proto
        .comments
        .iter()
        .position(|comment| comment.id == comment_id)
        .ok_or_else(|| format(locale, "prototype.errors.commentNotFound", &[("id", comment_id)]))?;
    let frame_id = proto.comments[index].frame_id.clone();
    match action {
        CommentAction::Resolve => proto.comments[index].resolved = true,
        CommentAction::Reopen => proto.comments[index].resolved = false,
        _ => {
            proto.comments.remove(index);
        }
    }
    Ok(frame_id)
}

pub(crate) fn prototype_comment_exec(app: &AppHandle, args: PrototypeCommentArgs) -> Result<PrototypeCommentsResult, String> {
    let locale = locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, mut proto) = load_prototype(db, locale, args.project_id, &args.id)?;
    let action = CommentAction::parse(locale, &args.action)?;
    let frame_id = match action {
        CommentAction::Add => add_comment(locale, &mut proto, &args)?,
        _ => change_comment(locale, &mut proto, &args, &action)?,
    };
    let write = PrototypeWrite {
        frame_id: Some(&frame_id),
        author: args.author.as_deref(),
        focus: args.selector.as_deref(),
        ..PrototypeWrite::new(args.project_id, &args.id)
    };
    save_prototype(app, db, write, &proto)?;
    Ok(PrototypeCommentsResult { id: args.id, comments: proto.comments })
}
