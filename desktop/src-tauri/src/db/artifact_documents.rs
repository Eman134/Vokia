use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use super::artifact_groups::normalize_group_ref;
use super::artifact_kinds::{find_kind, KIND_LINK, KIND_PLAN};
use super::artifact_links::normalize_source_url;
use super::artifact_document_insert::{insert_document, DocumentInsert};
use super::artifacts::{json_list, json_text, read_plan_artifact, Artifact, ARTIFACT_ID_PREFIX};
use super::backlog::ensure_project;
use super::connection::Db;
use super::error::DbError;
use super::prototype_body::{normalize_prototype_body, KIND_PROTOTYPE};
use super::prototype_design::with_design_frame;

pub const TITLE_MAX_CHARS: usize = 200;
pub const SUMMARY_MAX_CHARS: usize = 500;
pub const BODY_MAX_CHARS: usize = 100_000;
pub const FILE_PATH_MAX_CHARS: usize = 1000;
pub const KIND_FILE: &str = "arquivo";

const FENCE: &str = "```";
const CHECK_OPEN: &str = "- [ ]";
const CHECK_DONE_LOWER: &str = "- [x]";
const CHECK_DONE_UPPER: &str = "- [X]";
const CHECK_MARK_OFFSET: usize = 3;

const NOW_MS: &str = "CAST(unixepoch('subsec') * 1000 AS INTEGER)";

const DOCUMENT_COLUMNS: &str =
    "id, kind, title, summary, body, file_path, source_url, extraction_error, tags, tabs, author, group_id, archived_at, created_at, updated_at";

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

impl Db {
    pub fn create_artifact_document(
        &self,
        project_id: i64,
        new: NewArtifactDocument,
    ) -> Result<ArtifactDocument, DbError> {
        self.create_artifact_document_inner(project_id, new, true)
    }

    pub fn create_artifact_document_exact(
        &self,
        project_id: i64,
        new: NewArtifactDocument,
    ) -> Result<ArtifactDocument, DbError> {
        self.create_artifact_document_inner(project_id, new, false)
    }

    fn create_artifact_document_inner(
        &self,
        project_id: i64,
        new: NewArtifactDocument,
        add_design_frame: bool,
    ) -> Result<ArtifactDocument, DbError> {
        let kind = find_kind(&new.kind)
            .ok_or_else(|| DbError::UnknownArtifactKind(new.kind.clone()))?;
        let title = valid_title(&new.title)?;
        let summary = new.summary.unwrap_or_default();
        let mut body = new.body.unwrap_or_else(|| kind.template.to_string());
        if kind.kind == KIND_PROTOTYPE {
            body = normalize_prototype_body(&title, &body);
            if add_design_frame {
                body = with_design_frame(&body, crate::i18n::locale_from_db(self));
            }
        }
        let file_path = normalize_file_path(new.file_path.as_deref())?;
        if kind.kind == KIND_FILE && file_path.is_none() {
            return Err(DbError::MissingArtifactFilePath);
        }
        let source_url = normalize_source_url(new.source_url.as_deref())?;
        if kind.kind == KIND_LINK && source_url.is_none() {
            return Err(DbError::MissingArtifactSourceUrl);
        }
        check_length("resumo", &summary, SUMMARY_MAX_CHARS)?;
        if kind.kind != KIND_PROTOTYPE {
            check_length("corpo", &body, BODY_MAX_CHARS)?;
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let group_id = normalize_group_ref(&tx, project_id, new.group_id.as_deref())?;
        let tabs = new.tabs.unwrap_or_default();
        let tabs_json = serde_json::to_string(&tabs).unwrap_or_else(|_| "[]".to_string());
        let id = insert_document(
            &tx,
            project_id,
            &DocumentInsert {
                kind: kind.kind,
                title: &title,
                summary: &summary,
                body: &body,
                file_path: file_path.as_deref(),
                source_url: source_url.as_deref(),
                extraction_error: new.extraction_error.as_deref(),
                tags: &new.tags,
                tabs_json: Some(&tabs_json),
                author: new.author.as_deref(),
                group_id: group_id.as_deref(),
            },
        )?;
        let document = read_document(&tx, project_id, &id)?
            .ok_or_else(|| DbError::ArtifactNotFound(id.clone()))?;
        tx.commit()?;
        Ok(document)
    }

    pub fn update_artifact_document(
        &self,
        project_id: i64,
        id: &str,
        patch: ArtifactDocumentPatch,
    ) -> Result<ArtifactDocument, DbError> {
        reject_plan(id)?;
        if patch.title.is_none()
            && patch.summary.is_none()
            && patch.body.is_none()
            && patch.file_path.is_none()
            && patch.tags.is_none()
            && patch.tabs.is_none()
            && patch.group_id.is_none()
        {
            return Err(DbError::EmptyArtifactPatch);
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let current = read_document(&tx, project_id, id)?
            .ok_or_else(|| DbError::ArtifactNotFound(id.to_string()))?;
        if patch.expected_updated_at.is_some_and(|expected| expected != current.updated_at) {
            return Err(DbError::ArtifactConflict(id.to_string()));
        }
        let title = match &patch.title {
            Some(title) => valid_title(title)?,
            None => current.title,
        };
        let summary = patch.summary.unwrap_or(current.summary);
        let previous_body = current.body.clone();
        let body = match patch.body {
            Some(body) if current.kind == KIND_PROTOTYPE => normalize_prototype_body(&title, &body),
            Some(body) => body,
            None => current.body,
        };
        let file_path = match &patch.file_path {
            Some(raw) => {
                let normalized = normalize_file_path(Some(raw))?;
                if current.kind == KIND_FILE && normalized.is_none() {
                    return Err(DbError::MissingArtifactFilePath);
                }
                normalized
            }
            None => current.file_path,
        };
        let tags = patch.tags.unwrap_or(current.tags);
        let tabs = patch.tabs.unwrap_or(current.tabs);
        let tabs_json = serde_json::to_string(&tabs).unwrap_or_else(|_| "[]".to_string());
        let group_id = match &patch.group_id {
            Some(raw) => normalize_group_ref(&tx, project_id, Some(raw))?,
            None => current.group_id,
        };
        check_length("resumo", &summary, SUMMARY_MAX_CHARS)?;
        if current.kind != KIND_PROTOTYPE {
            check_length("corpo", &body, BODY_MAX_CHARS)?;
        }
        // Conteúdo novo resolve a falha de extração: o aviso não pode sobreviver ao que a pessoa colou.
        let extraction_error = current.extraction_error.filter(|_| body == previous_body);
        tx.execute(
            &format!(
                "UPDATE artifact_documents SET title = ?3, summary = ?4, body = ?5, file_path = ?6, tags = ?7, tabs = ?8, group_id = ?9, extraction_error = ?10, \
                 updated_at = MAX({NOW_MS}, updated_at + 1) WHERE project_id = ?1 AND id = ?2"
            ),
            params![project_id, id, title, summary, body, file_path, json_text(&tags)?, tabs_json, group_id, extraction_error],
        )?;
        let document = read_document(&tx, project_id, id)?
            .ok_or_else(|| DbError::ArtifactNotFound(id.to_string()))?;
        tx.commit()?;
        Ok(document)
    }

    pub fn delete_artifact_document(&self, project_id: i64, id: &str) -> Result<(), DbError> {
        reject_plan(id)?;
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let removed = conn.execute(
            "DELETE FROM artifact_documents WHERE project_id = ?1 AND id = ?2",
            params![project_id, id],
        )?;
        if removed == 0 {
            return Err(DbError::ArtifactNotFound(id.to_string()));
        }
        Ok(())
    }

    // O índice conta só os marcadores fora de blocos de código, na ordem do corpo.
    pub fn set_artifact_check(
        &self,
        project_id: i64,
        id: &str,
        index: usize,
        done: bool,
    ) -> Result<ArtifactDocument, DbError> {
        reject_plan(id)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let current = read_document(&tx, project_id, id)?
            .ok_or_else(|| DbError::ArtifactNotFound(id.to_string()))?;
        let body = toggle_check(&current.body, index, done)
            .ok_or(DbError::ArtifactCheckNotFound(index))?;
        tx.execute(
            &format!(
                "UPDATE artifact_documents SET body = ?3, \
                 updated_at = MAX({NOW_MS}, updated_at + 1) WHERE project_id = ?1 AND id = ?2"
            ),
            params![project_id, id, body],
        )?;
        let document = read_document(&tx, project_id, id)?
            .ok_or_else(|| DbError::ArtifactNotFound(id.to_string()))?;
        tx.commit()?;
        Ok(document)
    }

    pub fn set_artifact_archived(
        &self,
        project_id: i64,
        id: &str,
        archived: bool,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let archived_at = if archived {
            let millis = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_millis() as i64)
                .unwrap_or(0);
            Some(millis)
        } else {
            None
        };
        let table = if id.starts_with(ARTIFACT_ID_PREFIX) {
            "artifacts"
        } else {
            "artifact_documents"
        };
        let updated = conn.execute(
            &format!("UPDATE {table} SET archived_at = ?3 WHERE project_id = ?1 AND id = ?2"),
            params![project_id, id, archived_at],
        )?;
        if updated == 0 {
            return Err(DbError::ArtifactNotFound(id.to_string()));
        }
        Ok(())
    }

    pub fn list_artifact_summaries(&self, project_id: i64) -> Result<Vec<ArtifactSummary>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let mut statement = conn.prepare_cached(&format!(
            "SELECT id, '{KIND_PLAN}' AS kind, title, summary, NULL AS file_path, NULL AS source_url, tags, author, item_id, NULL AS group_id, archived_at, updated_at \
             FROM artifacts WHERE project_id = ?1 \
             UNION ALL \
             SELECT id, kind, title, summary, file_path, source_url, tags, author, item_id, group_id, archived_at, updated_at \
             FROM artifact_documents WHERE project_id = ?1 \
             ORDER BY updated_at DESC"
        ))?;
        let rows = statement.query_map([project_id], |row| Ok(summary_from_row(row)))?;
        rows.map(|row| -> Result<ArtifactSummary, DbError> { row? })
            .collect()
    }

    // Só o primeiro vínculo vale: atualizar o artefato em outra execução não o tira de onde nasceu.
    pub fn link_artifact_document(
        &self,
        project_id: i64,
        id: &str,
        item_id: &str,
        execution_id: Option<i64>,
    ) -> Result<bool, DbError> {
        let conn = self.conn()?;
        let changed = conn.execute(
            "UPDATE artifact_documents SET item_id = ?3, execution_id = ?4 \
             WHERE project_id = ?1 AND id = ?2 AND item_id IS NULL",
            params![project_id, id, item_id, execution_id],
        )?;
        Ok(changed > 0)
    }

    pub fn item_artifacts(
        &self,
        project_id: i64,
        item_id: &str,
        execution_id: Option<i64>,
    ) -> Result<Vec<LinkedArtifact>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let mut statement = conn.prepare_cached(
            "SELECT id, kind, title, summary, file_path, author, item_id, execution_id, created_at, updated_at \
             FROM artifact_documents \
             WHERE project_id = ?1 AND item_id = ?2 AND (?3 IS NULL OR execution_id = ?3) \
             ORDER BY created_at, id",
        )?;
        let rows = statement.query_map(params![project_id, item_id, execution_id], |row| {
            Ok(LinkedArtifact {
                id: row.get(0)?,
                kind: row.get(1)?,
                title: row.get(2)?,
                summary: row.get(3)?,
                file_path: row.get(4)?,
                author: row.get(5)?,
                item_id: row.get(6)?,
                execution_id: row.get(7)?,
                created_at: row.get(8)?,
                updated_at: row.get(9)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn get_artifact(&self, project_id: i64, id: &str) -> Result<ArtifactDetail, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let detail = if id.starts_with(ARTIFACT_ID_PREFIX) {
            read_plan_artifact(&conn, project_id, id)?.map(ArtifactDetail::Plan)
        } else {
            read_document(&conn, project_id, id)?.map(ArtifactDetail::Document)
        };
        detail.ok_or_else(|| DbError::ArtifactNotFound(id.to_string()))
    }
}

pub(super) fn reject_plan(id: &str) -> Result<(), DbError> {
    if id.starts_with(ARTIFACT_ID_PREFIX) {
        return Err(DbError::ArtifactReadOnly(id.to_string()));
    }
    Ok(())
}

fn valid_title(title: &str) -> Result<String, DbError> {
    let trimmed = title.trim();
    if trimmed.is_empty() {
        return Err(DbError::EmptyArtifactTitle);
    }
    check_length("título", trimmed, TITLE_MAX_CHARS)?;
    Ok(trimmed.to_string())
}

fn normalize_file_path(raw: Option<&str>) -> Result<Option<String>, DbError> {
    let Some(trimmed) = raw.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    check_length("caminho do arquivo", trimmed, FILE_PATH_MAX_CHARS)?;
    Ok(Some(trimmed.to_string()))
}

pub(super) fn check_length(field: &'static str, text: &str, max: usize) -> Result<(), DbError> {
    if text.chars().count() > max {
        return Err(DbError::ArtifactFieldTooLong { field, max });
    }
    Ok(())
}

pub(super) fn read_document(
    conn: &Connection,
    project_id: i64,
    id: &str,
) -> Result<Option<ArtifactDocument>, DbError> {
    conn.query_row(
        &format!("SELECT {DOCUMENT_COLUMNS} FROM artifact_documents WHERE project_id = ?1 AND id = ?2"),
        params![project_id, id],
        |row| Ok(document_from_row(row)),
    )
    .optional()?
    .transpose()
}

pub(super) fn parse_tabs_json(raw: Option<String>) -> Vec<ArtifactTab> {
    raw.and_then(|text| serde_json::from_str::<Vec<ArtifactTab>>(&text).ok())
        .unwrap_or_default()
}

fn document_from_row(row: &Row<'_>) -> Result<ArtifactDocument, DbError> {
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
        group_id: row.get("group_id")?,
        archived_at: row.get("archived_at").ok().flatten(),
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
        id,
    })
}

fn summary_from_row(row: &Row<'_>) -> Result<ArtifactSummary, DbError> {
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
        group_id: row.get("group_id")?,
        archived_at: row.get("archived_at").ok().flatten(),
        updated_at: row.get("updated_at")?,
        id,
    })
}

fn is_check_line(line: &str) -> bool {
    let trimmed = line.trim_start();
    [CHECK_OPEN, CHECK_DONE_LOWER, CHECK_DONE_UPPER]
        .iter()
        .any(|marker| trimmed.starts_with(marker))
}

// Troca o índice-ésimo marcador "- [ ]"/"- [x]" fora de blocos cercados por crases; None se o índice não existe.
fn toggle_check(body: &str, index: usize, done: bool) -> Option<String> {
    let mut in_fence = false;
    let mut seen = 0;
    let mut out = String::with_capacity(body.len());
    let mut changed = false;
    for line in body.split_inclusive('\n') {
        if line.trim_start().starts_with(FENCE) {
            in_fence = !in_fence;
        } else if !in_fence && is_check_line(line) {
            if seen == index {
                let mark_at = line.len() - line.trim_start().len() + CHECK_MARK_OFFSET;
                out.push_str(&line[..mark_at]);
                out.push(if done { 'x' } else { ' ' });
                out.push_str(&line[mark_at + 1..]);
                seen += 1;
                changed = true;
                continue;
            }
            seen += 1;
        }
        out.push_str(line);
    }
    changed.then_some(out)
}

#[cfg(test)]
#[path = "../../tests/artifact_documents_tests.rs"]
mod tests;
