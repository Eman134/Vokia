use super::{extract_thread_title, fallback_title_from_text};

#[test]
fn extracts_and_strips_thread_title_tag() {
    let raw = "<thread_title>Configurar Blender MCP</thread_title>\nSim, instale o uv primeiro.";
    let (title, body) = extract_thread_title(raw);
    assert_eq!(title.as_deref(), Some("Configurar Blender MCP"));
    assert_eq!(body, "Sim, instale o uv primeiro.");
    assert_eq!(
        fallback_title_from_text("Como instalar Blender MCP no Claude?").as_deref(),
        Some("Como instalar Blender MCP no Claude?")
    );
}
