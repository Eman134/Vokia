use rusqlite::Row;
use serde::{Deserialize, Serialize};

use super::artifact_documents::parse_tabs_json;
use super::artifacts::{json_list, Artifact};
use super::error::DbError;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactTab {
    pub id: String,
    pub title: String,
    pub body: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactDocument {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    pub body: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    // Por que o conteúdo do link não pôde ser extraído; ausente quando deu certo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extraction_error: Option<String>,
    pub tags: Vec<String>,
    #[serde(default)]
    pub tabs: Vec<ArtifactTab>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    // Origem gravada na criação: card em execução ou thread avulsa que produziu o artefato.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_room_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactSummary {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_url: Option<String>,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_room_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<i64>,
    pub updated_at: i64,
}

// Artefato produzido durante a execução de um card: aparece na conversa e na galeria do card.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkedArtifact {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub summary: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    pub item_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub execution_id: Option<i64>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum ArtifactDetail {
    Plan(Artifact),
    Document(ArtifactDocument),
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewArtifactDocument {
    pub kind: String,
    pub title: String,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub file_path: Option<String>,
    #[serde(default)]
    pub source_url: Option<String>,
    // Só a importação de link preenche; não faz parte do contrato de create_artifact.
    #[serde(skip)]
    pub extraction_error: Option<String>,
    // Vem da sessão do agente, nunca do chamador.
    #[serde(skip)]
    pub origin_room_id: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub tabs: Option<Vec<ArtifactTab>>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub group_id: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactDocumentPatch {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub summary: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
    #[serde(default)]
    pub file_path: Option<String>,
    #[serde(default)]
    pub tags: Option<Vec<String>>,
    #[serde(default)]
    pub tabs: Option<Vec<ArtifactTab>>,
    #[serde(default)]
    pub group_id: Option<String>,
    #[serde(default)]
    pub expected_updated_at: Option<i64>,
}

pub(super) fn document_from_row(row: &Row<'_>) -> Result<ArtifactDocument, DbError> {
    let id: String = row.get("id")?;
    Ok(ArtifactDocument {
        kind: row.get("kind")?,
        title: row.get("title")?,
        summary: row.get("summary")?,
        body: row.get("body")?,
        file_path: row.get("file_path")?,
        source_url: row.get("source_url")?,
        extraction_error: row.get("extraction_error")?,
        tags: json_list(row, "tags", &id)?,
        tabs: parse_tabs_json(row.get("tabs").ok()),
        author: row.get("author")?,
        item_id: row.get("item_id")?,
        origin_room_id: row.get("origin_room_id")?,
        group_id: row.get("group_id")?,
        archived_at: row.get("archived_at").ok().flatten(),
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        id,
    })
}

pub(super) fn summary_from_row(row: &Row<'_>) -> Result<ArtifactSummary, DbError> {
    let id: String = row.get("id")?;
    Ok(ArtifactSummary {
        kind: row.get("kind")?,
        title: row.get("title")?,
        summary: row.get("summary")?,
        file_path: row.get("file_path")?,
        source_url: row.get("source_url")?,
        tags: json_list(row, "tags", &id)?,
        author: row.get("author")?,
        item_id: row.get("item_id")?,
        origin_room_id: row.get("origin_room_id")?,
        group_id: row.get("group_id")?,
        archived_at: row.get("archived_at").ok().flatten(),
        updated_at: row.get("updated_at")?,
        id,
    })
}
