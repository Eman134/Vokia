use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{format, locale_from_app, Locale};

use super::flow::flow_warnings;
use super::model::{load_prototype, PrototypeDocument, PrototypeFrame};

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
    pub flow_warnings: Vec<String>,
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

fn extract_html_highlights(html: &str) -> Vec<String> {
    let mut items = Vec::new();
    let lower = html.to_lowercase();
    for tag in ["h1", "h2", "h3", "button", "section", "header", "nav", "main", "form"] {
        let open = format!("<{tag}");
        let mut cursor = 0;
        while let Some(pos) = lower[cursor..].find(&open) {
            let start = cursor + pos;
            let Some(gt_rel) = html[start..].find('>') else { break };
            let tag_end = start + gt_rel + 1;
            let close = format!("</{tag}>");
            let inner = lower[tag_end..]
                .find(&close)
                .map(|end_rel| html[tag_end..tag_end + end_rel].trim())
                .unwrap_or("");
            let plain: String = inner
                .split('<')
                .enumerate()
                .map(|(i, part)| if i == 0 { part } else { part.split_once('>').map(|(_, r)| r).unwrap_or("") })
                .collect::<Vec<_>>()
                .join(" ");
            let clean = plain.split_whitespace().collect::<Vec<_>>().join(" ");
            if !clean.is_empty() && clean.len() <= 80 {
                items.push(format!("<{tag}> \"{clean}\""));
                if items.len() >= 12 {
                    return items;
                }
            }
            cursor = tag_end;
        }
    }
    items
}

fn build_tree_summary(locale: Locale, proto: &PrototypeDocument, frame_filter: Option<&str>) -> String {
    let mut lines = Vec::new();
    for frame in &proto.frames {
        if let Some(target) = frame_filter {
            if frame.id != target {
                continue;
            }
        }
        let device = frame.device.as_deref().unwrap_or("custom");
        let html_len = frame.html.as_deref().map(str::len).unwrap_or(0);
        lines.push(format!(
            "Frame #{} \"{}\" [{}] ({}x{}, rev {}, {} bytes HTML)",
            frame.id, frame.title, device, frame.width, frame.height, frame.revision, html_len
        ));
        if let Some(ref html) = frame.html {
            for item in extract_html_highlights(html) {
                lines.push(format!("  - {item}"));
            }
        } else {
            for root_id in &frame.root_ids {
                format_node_tree(frame, root_id, 1, &mut lines);
            }
        }
    }
    for comment in proto.comments.iter().filter(|c| !c.resolved && frame_filter.is_none_or(|fid| fid == c.frame_id)) {
        lines.push(format(
            locale,
            "prototype.tree.comment",
            &[("id", &comment.id), ("frameId", &comment.frame_id), ("selector", &comment.selector), ("author", &comment.author), ("text", &comment.text)],
        ));
    }
    if !proto.assets.is_empty() {
        let names = proto.assets.keys().map(|name| format!("asset:{name}")).collect::<Vec<_>>().join(", ");
        lines.push(format(locale, "prototype.tree.assets", &[("names", &names)]));
    }
    lines.join("\n")
}

pub(crate) fn prototype_read_layers_exec(
    app: &AppHandle,
    args: PrototypeReadLayersArgs,
) -> Result<PrototypeReadResult, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let locale = locale_from_app(app);
    let (doc, mut proto) = load_prototype(db, locale, args.project_id, &args.id)?;
    let tree = build_tree_summary(locale, &proto, args.frame_id.as_deref());
    let flow_warnings = flow_warnings(locale, &proto);
    // Sem frameId, omite o HTML completo para economizar tokens; com frameId, devolve só o HTML do frame alvo.
    for data in proto.assets.values_mut() {
        data.clear();
    }
    for frame in &mut proto.frames {
        let keep_html = args.frame_id.as_deref().is_some_and(|fid| fid == frame.id);
        if !keep_html {
            frame.html = None;
        }
    }
    Ok(PrototypeReadResult {
        id: doc.id,
        title: doc.title,
        updated_at: doc.updated_at,
        tree,
        flow_warnings,
        document: proto,
    })
}

pub(crate) fn prototype_find_layers_exec(
    app: &AppHandle,
    args: PrototypeFindLayersArgs,
) -> Result<Vec<PrototypeLayerMatch>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (_doc, proto) = load_prototype(db, locale_from_app(app), args.project_id, &args.id)?;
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
        if let Some(ref html) = frame.html {
            let lower_html = html.to_lowercase();
            let title_lower = frame.title.to_lowercase();
            let id_lower = frame.id.to_lowercase();
            let text_ok = q_text
                .as_deref()
                .is_none_or(|q| lower_html.contains(q) || title_lower.contains(q));
            let name_ok = q_name
                .as_deref()
                .is_none_or(|q| title_lower.contains(q) || id_lower.contains(q) || lower_html.contains(q));
            let tag_ok = q_tag
                .as_deref()
                .is_none_or(|q| lower_html.contains(&format!("<{q}")));
            if text_ok && name_ok && tag_ok {
                let snippet = q_text
                    .as_deref()
                    .or(q_name.as_deref())
                    .and_then(|q| lower_html.find(q))
                    .map(|pos| {
                        let mut start = pos.saturating_sub(40);
                        while start > 0 && !html.is_char_boundary(start) {
                            start -= 1;
                        }
                        let mut end = (pos + 120).min(html.len());
                        while end < html.len() && !html.is_char_boundary(end) {
                            end += 1;
                        }
                        html[start..end].trim().to_string()
                    });
                matches.push(PrototypeLayerMatch {
                    frame_id: frame.id.clone(),
                    layer_id: frame.id.clone(),
                    tag: q_tag.clone().unwrap_or_else(|| "html".to_string()),
                    name: frame.title.clone(),
                    text: snippet,
                });
            }
            continue;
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

