use serde_json::{json, Value};

use crate::i18n::{text, Locale};

pub const DESIGN_FRAME_ID: &str = "frame-design";

const DESIGN_TEMPLATE: &str = include_str!("prototype_design.html");
const DESIGN_WIDTH: i64 = 880;
const DESIGN_HEIGHT: i64 = 900;
const FRAME_GAP: i64 = 96;
const TOKENS_OPEN: &str = "<style data-design-tokens>";
const STYLE_CLOSE: &str = "</style>";
const LABELS: [&str; 14] = [
    "title", "intro", "colors", "typography", "components", "headline", "subtitle", "body", "caption", "primary",
    "secondary", "inputPlaceholder", "cardTitle", "cardText",
];

fn design_html(locale: Locale) -> String {
    let lang = DESIGN_TEMPLATE.replace("{{lang}}", locale.tag());
    LABELS.iter().fold(lang, |html, label| {
        html.replace(&format!("{{{{{label}}}}}"), text(locale, &format!("prototype.design.{label}")))
    })
}

fn next_x(frames: &[Value]) -> i64 {
    let right = |frame: &Value| frame["x"].as_i64().unwrap_or(0) + frame["width"].as_i64().unwrap_or(0) + FRAME_GAP;
    frames.iter().map(right).max().unwrap_or(0)
}

// Todo protótipo nasce com um frame de design: as variáveis `--p-*` e os componentes base que as outras telas seguem.
pub fn with_design_frame(body: &str, locale: Locale) -> String {
    let Ok(mut document) = serde_json::from_str::<Value>(body) else {
        return body.to_string();
    };
    let Some(frames) = document.get_mut("frames").and_then(Value::as_array_mut) else {
        return body.to_string();
    };
    if frames.iter().any(|frame| frame["id"] == json!(DESIGN_FRAME_ID)) {
        return body.to_string();
    }
    let x = next_x(frames);
    frames.push(json!({
        "id": DESIGN_FRAME_ID,
        "title": text(locale, "prototype.design.frameTitle"),
        "width": DESIGN_WIDTH,
        "height": DESIGN_HEIGHT,
        "x": x,
        "y": 0,
        "revision": 1,
        "device": "custom",
        "html": design_html(locale),
    }));
    document.to_string()
}

// O bloco de variáveis do frame de design vale para todas as telas (canvas, inspeção e exportação).
pub fn design_tokens_css(html: &str) -> Option<&str> {
    let start = html.find(TOKENS_OPEN)? + TOKENS_OPEN.len();
    let end = html[start..].find(STYLE_CLOSE)? + start;
    Some(html[start..end].trim())
}
