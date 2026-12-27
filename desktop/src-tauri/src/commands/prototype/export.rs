use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{design_tokens_css, DbState, DESIGN_FRAME_ID};
use crate::i18n::{format, locale_from_app};

use crate::commands::artifacts::{absolutize_in_project, resolve_contained_in_project};

use super::components::expand_components;
use super::model::{load_prototype, PrototypeDocument, PrototypeFrame, PrototypeTokens};

pub(super) const EXPORT_ROOT: &str = "prototypes";
const INDEX_FILE: &str = "index.html";
// No arquivo exportado, `data-go-to` vira navegação entre os HTMLs dos frames.
const GO_TO_SCRIPT: &str = "<script>document.addEventListener('click',function(e){var t=e.target.closest&&e.target.closest('[data-go-to]');if(t){e.preventDefault();location.href=t.getAttribute('data-go-to')+'.html';}});</script>";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeExportArgs {
    pub project_id: i64,
    pub id: String,
    #[serde(default)]
    pub dir: Option<String>,
    #[serde(skip)]
    pub contain_in_project: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeExportResult {
    pub dir: String,
    pub files: Vec<String>,
}

fn font_stack(font: &str) -> &'static str {
    match font {
        "serif" => "Georgia, \"Times New Roman\", serif",
        "mono" => "ui-monospace, SFMono-Regular, Consolas, monospace",
        "rounded" => "ui-rounded, Nunito, \"Segoe UI\", sans-serif",
        _ => "-apple-system, BlinkMacSystemFont, \"Segoe UI\", Inter, sans-serif",
    }
}

// Espelha tokenCssBlock do frontend: o HTML dos frames usa as variáveis --p-*.
fn token_css(tokens: &PrototypeTokens) -> String {
    let dark = tokens.theme == "dark";
    let pick = |dark_value: &str, light_value: &str| if dark { dark_value.to_string() } else { light_value.to_string() };
    format!(
        ":where(:root) {{ color-scheme: {}; --p-radius: {}px; --p-gap: {}px; --p-font: {}; --p-bg: {}; --p-surface: {}; --p-ink: {}; --p-muted: {}; --p-line: {}; --p-accent: {}; }}",
        pick("dark", "light"),
        tokens.radius,
        tokens.gap,
        font_stack(&tokens.font),
        pick("#18181b", "#ffffff"),
        pick("#232328", "#f8f7f4"),
        pick("#f4f4f5", "#18181b"),
        pick("#a1a1aa", "#64646f"),
        pick("#32323a", "#e4e2dc"),
        pick("#f58a5b", "#c94a1d"),
    )
}

// Variáveis base dos tokens, sobrescritas pelas do frame de design quando ele existe.
pub(super) fn theme_css(proto: &PrototypeDocument) -> String {
    let design = proto
        .frames
        .iter()
        .find(|frame| frame.id == DESIGN_FRAME_ID)
        .and_then(|frame| frame.html.as_deref())
        .and_then(design_tokens_css)
        .unwrap_or_default();
    format!("{}\n{design}", token_css(&proto.tokens))
}

pub(super) fn inline_assets(html: &str, proto: &PrototypeDocument) -> String {
    proto.assets.iter().fold(html.to_string(), |acc, (name, data)| acc.replace(&format!("asset:{name}"), data))
}

fn standalone_html(proto: &PrototypeDocument, frame: &PrototypeFrame) -> String {
    let style = format!("<style>{}</style>", theme_css(proto));
    let body = inline_assets(&expand_components(frame.html.as_deref().unwrap_or_default(), &proto.components), proto);
    let lower = body.to_ascii_lowercase();
    match (lower.find("</head>"), lower.rfind("</body>")) {
        (Some(head), Some(end)) if head < end => {
            format!("{}{style}{}{GO_TO_SCRIPT}{}", &body[..head], &body[head..end], &body[end..])
        }
        _ => format!("<!DOCTYPE html><html><head><meta charset=\"UTF-8\">{style}</head><body>{body}{GO_TO_SCRIPT}</body></html>"),
    }
}

fn index_html(title: &str, proto: &PrototypeDocument) -> String {
    let links: String = proto
        .frames
        .iter()
        .map(|frame| format!("<li><a href=\"{}.html\">{}</a> <small>{}×{}</small></li>", frame.id, html_escape(&frame.title), frame.width, frame.height))
        .collect();
    format!("<!DOCTYPE html><html><head><meta charset=\"UTF-8\"><title>{0}</title></head><body><h1>{0}</h1><ul>{links}</ul></body></html>", html_escape(title))
}

fn html_escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

// index.html com a lista de telas e um HTML independente por frame.
pub(super) fn preview_files(title: &str, proto: &PrototypeDocument) -> Vec<(String, String)> {
    let screens = proto.frames.iter().map(|frame| (format!("{}.html", frame.id), standalone_html(proto, frame)));
    std::iter::once((INDEX_FILE.to_string(), index_html(title, proto))).chain(screens).collect()
}

fn write_file(dir: &Path, name: &str, content: &str) -> Result<String, String> {
    let path = dir.join(name);
    std::fs::write(&path, content).map_err(|err| format!("{}: {err}", path.display()))?;
    Ok(path.display().to_string())
}

pub(crate) fn prototype_export_exec(app: &AppHandle, args: PrototypeExportArgs) -> Result<PrototypeExportResult, String> {
    let locale = locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let (doc, proto) = load_prototype(db, locale, args.project_id, &args.id)?;
    let relative = args.dir.map(PathBuf::from).unwrap_or_else(|| Path::new(EXPORT_ROOT).join(&args.id));
    let dir = if args.contain_in_project {
        resolve_contained_in_project(db, args.project_id, &relative, locale)?
    } else {
        absolutize_in_project(db, args.project_id, &relative)
    };
    std::fs::create_dir_all(&dir)
        .map_err(|err| format(locale, "prototype.errors.exportFailed", &[("path", &dir.display().to_string()), ("error", &err.to_string())]))?;
    let files = preview_files(&doc.title, &proto)
        .iter()
        .map(|(name, html)| write_file(&dir, name, html))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(PrototypeExportResult { dir: dir.display().to_string(), files })
}
