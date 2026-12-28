use rusqlite::{params, Connection};

use super::artifacts::json_text;
use super::error::DbError;

#[derive(Default)]
pub(super) struct DocumentInsert<'a> {
    pub kind: &'a str,
    pub title: &'a str,
    pub summary: &'a str,
    pub body: &'a str,
    pub file_path: Option<&'a str>,
    pub source_url: Option<&'a str>,
    pub extraction_error: Option<&'a str>,
    pub tags: &'a [String],
    pub tabs_json: Option<&'a str>,
    pub author: Option<&'a str>,
    pub origin_room_id: Option<&'a str>,
    pub group_id: Option<&'a str>,
}

// Numera globalmente dentro do tipo para evitar colisão de IDs entre projetos; quem chama já validou os campos e abriu a transação.
pub(super) fn insert_document(
    conn: &Connection,
    project_id: i64,
    document: &DocumentInsert<'_>,
) -> Result<String, DbError> {
    let seq: i64 = conn.query_row(
        "SELECT COALESCE(MAX(seq), 0) + 1 FROM artifact_documents WHERE kind = ?1",
        params![document.kind],
        |row| row.get(0),
    )?;
    let id = format!("{}-{seq}", document.kind);
    conn.execute(
        "INSERT INTO artifact_documents \
         (project_id, id, kind, seq, title, summary, body, file_path, source_url, extraction_error, tags, tabs, author, group_id, origin_room_id, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, \
         CAST(unixepoch('subsec') * 1000 AS INTEGER), CAST(unixepoch('subsec') * 1000 AS INTEGER))",
        params![
            project_id,
            id,
            document.kind,
            seq,
            document.title,
            document.summary,
            document.body,
            document.file_path,
            document.source_url,
            document.extraction_error,
            json_text(document.tags)?,
            document.tabs_json.unwrap_or("[]"),
            document.author,
            document.group_id,
            document.origin_room_id,
        ],
    )?;
    Ok(id)
}
