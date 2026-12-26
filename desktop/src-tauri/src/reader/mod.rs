mod document;
mod html;
mod web;

pub use document::{document_to_markdown, ensure_supported, file_to_text, locate_project_file, resolve_project_file};
pub use web::scrape;

// Leitura feita no próprio Vokia: nada sai da máquina além do GET da página pedida.
#[derive(Debug)]
pub enum ReadError {
    Failed(String),
    // O conteúdo existe, mas só um serviço com navegador ou OCR (a Firecrawl) consegue lê-lo.
    NeedsCloud(String),
}

fn front_matter(source: &str, title: Option<&str>, markdown: &str) -> String {
    let title = title
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(|title| format!("title: {title}\n"))
        .unwrap_or_default();
    format!("---\nsource: {source}\n{title}---\n\n{}", markdown.trim())
}
