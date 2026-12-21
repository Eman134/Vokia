use serde_json::{json, Value};

pub const KIND_PROTOTYPE: &str = "prototipo";

const HTML_MARKERS: &[&str] = &[
    "<!doctype",
    "<html",
    "<head",
    "<body",
    "<div",
    "<main",
    "<section",
    "<header",
    "<nav",
    "<form",
    "<button",
    "<style",
    "<svg",
    "<table",
    "<h1",
    "<h2",
    "<h3",
    "<p>",
    "<p ",
    "<span",
    "<article",
    "<aside",
    "<footer",
];

pub fn looks_like_html(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return true;
    }
    if trimmed.starts_with('<') && trimmed.contains('>') {
        return true;
    }
    let lower = trimmed.to_ascii_lowercase();
    HTML_MARKERS.iter().any(|marker| lower.contains(marker))
}

pub fn ensure_prototype_body_is_visual(body: &str) -> Result<(), &'static str> {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    let is_document = serde_json::from_str::<Value>(trimmed)
        .ok()
        .is_some_and(|value| value.get("frames").is_some_and(Value::is_array));
    if is_document || looks_like_html(trimmed) {
        return Ok(());
    }
    Err("O artefato 'prototipo' aceita apenas telas em HTML/CSS/JS (ou JSON com frames), não texto ou Markdown. Para inventário/documentação, use kind 'documento'.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejeita_markdown_cru_no_prototipo() {
        assert!(ensure_prototype_body_is_visual("# Inventário de telas\n\n| Tela | Fonte |").is_err());
        assert!(ensure_prototype_body_is_visual("").is_ok());
        assert!(ensure_prototype_body_is_visual("<!DOCTYPE html><html><body><h1>Tela</h1></body></html>").is_ok());
        assert!(ensure_prototype_body_is_visual(r#"{"schemaVersion":2,"frames":[]}"#).is_ok());
    }
}

const SCHEMA_VERSION: i64 = 2;
const MAIN_FRAME_ID: &str = "frame-main";
const MAIN_FRAME_WIDTH: i64 = 1024;
const MAIN_FRAME_HEIGHT: i64 = 720;
const MAIN_FRAME_DEVICE: &str = "laptop";

// Agentes costumam mandar o HTML cru em `body`; o canvas só entende o documento de frames.
// Um JSON com `frames` passa como está; qualquer outro texto vira o HTML do frame principal.
pub fn normalize_prototype_body(title: &str, body: &str) -> String {
    let trimmed = body.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    let is_document = serde_json::from_str::<Value>(trimmed)
        .ok()
        .is_some_and(|value| value.get("frames").is_some_and(Value::is_array));
    if is_document {
        return body.to_string();
    }
    json!({
        "schemaVersion": SCHEMA_VERSION,
        "tokens": { "radius": 10, "gap": 14, "theme": "light" },
        "frames": [{
            "id": MAIN_FRAME_ID,
            "title": title,
            "width": MAIN_FRAME_WIDTH,
            "height": MAIN_FRAME_HEIGHT,
            "x": 0,
            "y": 0,
            "revision": 1,
            "device": MAIN_FRAME_DEVICE,
            "html": trimmed,
        }],
    })
    .to_string()
}
