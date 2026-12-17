use serde_json::{json, Value};

pub const KIND_PROTOTYPE: &str = "prototipo";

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
