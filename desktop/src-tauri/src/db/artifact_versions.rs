use rusqlite::{params, OptionalExtension, Row};
use serde::Serialize;

use super::artifact_documents::{parse_tabs_json, read_document, ArtifactDocument, ArtifactTab, NewArtifactDocument};
use super::backlog::ensure_project;
use super::connection::Db;
use super::error::DbError;

const NOW_MS: &str = "CAST(unixepoch('subsec') * 1000 AS INTEGER)";
const VERSION_LABEL_MAX_CHARS: usize = 120;
const TURN_TEXT_MAX_CHARS: usize = 6000;
const VERSION_COLUMNS: &str =
    "id, artifact_id, label, title, summary, body, tabs, author, created_at, turn_prompt, turn_response";

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactVersion {
    pub id: i64,
    pub artifact_id: String,
    pub label: String,
    pub title: String,
    pub summary: String,
    pub body: String,
    pub tabs: Vec<ArtifactTab>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    pub created_at: i64,
    // Pedido e resposta do turno do agente que gravou depois deste snapshot; nulos até o turno terminar.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_prompt: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub turn_response: Option<String>,
}

impl ArtifactVersion {
    pub fn has_turn(&self) -> bool {
        self.turn_prompt.is_some()
    }
}

fn clipped(text: &str) -> String {
    text.chars().take(TURN_TEXT_MAX_CHARS).collect()
}

fn version_from_row(row: &Row<'_>) -> rusqlite::Result<ArtifactVersion> {
    Ok(ArtifactVersion {
        id: row.get("id")?,
        artifact_id: row.get("artifact_id")?,
        label: row.get("label")?,
        title: row.get("title")?,
        summary: row.get("summary")?,
        body: row.get("body")?,
        tabs: parse_tabs_json(row.get("tabs").ok()),
        author: row.get("author")?,
        created_at: row.get("created_at")?,
        turn_prompt: row.get("turn_prompt")?,
        turn_response: row.get("turn_response")?,
    })
}

impl Db {
    pub fn list_artifact_versions(
        &self,
        project_id: i64,
        artifact_id: &str,
    ) -> Result<Vec<ArtifactVersion>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let mut stmt = conn.prepare_cached(&format!(
            "SELECT {VERSION_COLUMNS}
             FROM artifact_versions
             WHERE project_id = ?1 AND artifact_id = ?2
             ORDER BY created_at DESC, id DESC"
        ))?;
        let rows = stmt
            .query_map(params![project_id, artifact_id], version_from_row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn save_artifact_version(
        &self,
        project_id: i64,
        artifact_id: &str,
        label: Option<&str>,
        author: Option<&str>,
    ) -> Result<ArtifactVersion, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let current = read_document(&tx, project_id, artifact_id)?
            .ok_or_else(|| DbError::ArtifactNotFound(artifact_id.to_string()))?;
        let clean_label: String = label
            .unwrap_or_default()
            .trim()
            .chars()
            .take(VERSION_LABEL_MAX_CHARS)
            .collect();
        let tabs_json = serde_json::to_string(&current.tabs).unwrap_or_else(|_| "[]".to_string());
        let version_author = author.map(str::to_string).or(current.author);
        tx.execute(
            &format!(
                "INSERT INTO artifact_versions
                 (project_id, artifact_id, label, title, summary, body, tabs, author, created_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, {NOW_MS})"
            ),
            params![
                project_id,
                artifact_id,
                clean_label,
                current.title,
                current.summary,
                current.body,
                tabs_json,
                version_author,
            ],
        )?;
        let version_id = tx.last_insert_rowid();
        let version = tx.query_row(
            &format!("SELECT {VERSION_COLUMNS} FROM artifact_versions WHERE id = ?1"),
            params![version_id],
            version_from_row,
        )?;
        tx.commit()?;
        Ok(version)
    }

    // Os snapshots que o agente abriu desde o início do turno, e que ainda não têm conversa, ficam com a deste turno.
    pub fn attach_turn_to_artifact_versions(
        &self,
        project_id: i64,
        author: &str,
        since_ms: i64,
        prompt: &str,
        response: &str,
    ) -> Result<usize, DbError> {
        let conn = self.conn()?;
        let updated = conn.execute(
            "UPDATE artifact_versions SET turn_prompt = ?4, turn_response = ?5
             WHERE project_id = ?1 AND author = ?2 AND created_at >= ?3 AND turn_prompt IS NULL",
            params![project_id, author, since_ms, clipped(prompt), clipped(response)],
        )?;
        Ok(updated)
    }

    pub fn restore_artifact_version(
        &self,
        project_id: i64,
        artifact_id: &str,
        version_id: i64,
    ) -> Result<ArtifactDocument, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let version = tx
            .query_row(
                &format!(
                    "SELECT {VERSION_COLUMNS} FROM artifact_versions
                     WHERE project_id = ?1 AND artifact_id = ?2 AND id = ?3"
                ),
                params![project_id, artifact_id, version_id],
                version_from_row,
            )
            .optional()?
            .ok_or_else(|| DbError::ArtifactNotFound(format!("{artifact_id}@v{version_id}")))?;
        let tabs_json = serde_json::to_string(&version.tabs).unwrap_or_else(|_| "[]".to_string());
        tx.execute(
            &format!(
                "UPDATE artifact_documents
                 SET title = ?3, summary = ?4, body = ?5, tabs = ?6,
                     updated_at = MAX({NOW_MS}, updated_at + 1)
                 WHERE project_id = ?1 AND id = ?2"
            ),
            params![project_id, artifact_id, version.title, version.summary, version.body, tabs_json],
        )?;
        let document = read_document(&tx, project_id, artifact_id)?
            .ok_or_else(|| DbError::ArtifactNotFound(artifact_id.to_string()))?;
        tx.commit()?;
        Ok(document)
    }

    pub fn duplicate_artifact_document(
        &self,
        project_id: i64,
        artifact_id: &str,
        copy_suffix: &str,
    ) -> Result<ArtifactDocument, DbError> {
        let conn = self.conn()?;
        let source = read_document(&conn, project_id, artifact_id)?
            .ok_or_else(|| DbError::ArtifactNotFound(artifact_id.to_string()))?;
        drop(conn);
        let max_base = super::artifact_documents::TITLE_MAX_CHARS.saturating_sub(copy_suffix.chars().count() + 1);
        let base_title: String = source.title.chars().take(max_base).collect();
        let title = format!("{} {}", base_title.trim_end(), copy_suffix);
        self.create_artifact_document(
            project_id,
            NewArtifactDocument {
                kind: source.kind,
                title,
                summary: Some(source.summary),
                body: Some(source.body),
                file_path: source.file_path,
                source_url: source.source_url,
                extraction_error: source.extraction_error,
                tags: source.tags,
                tabs: Some(source.tabs),
                author: source.author,
                group_id: source.group_id,
                origin_room_id: None,
            },
        )
    }
}
