use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use super::backlog::ensure_project;
use super::connection::Db;
use super::error::DbError;

pub const GROUP_NAME_MAX_CHARS: usize = 120;
pub const GROUP_DESC_MAX_CHARS: usize = 500;
pub const GROUP_ID_PREFIX: &str = "grupo";

const NOW_MS: &str = "CAST(unixepoch('subsec') * 1000 AS INTEGER)";
const GROUP_COLUMNS: &str = "id, name, description, color, sort_order, created_at, updated_at";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactGroup {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub sort_order: i64,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewArtifactGroup {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub sort_order: Option<i64>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactGroupPatch {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
    #[serde(default)]
    pub sort_order: Option<i64>,
}

impl Db {
    pub fn list_artifact_groups(&self, project_id: i64) -> Result<Vec<ArtifactGroup>, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let mut stmt = conn.prepare_cached(&format!(
            "SELECT {GROUP_COLUMNS} FROM artifact_groups \
             WHERE project_id = ?1 ORDER BY sort_order ASC, updated_at DESC"
        ))?;
        let rows = stmt.query_map([project_id], group_from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }

    pub fn create_artifact_group(
        &self,
        project_id: i64,
        new: NewArtifactGroup,
    ) -> Result<ArtifactGroup, DbError> {
        let name = valid_group_name(&new.name)?;
        let description = new.description.unwrap_or_default();
        check_group_length("descrição", &description, GROUP_DESC_MAX_CHARS)?;
        let color = normalize_color(new.color.as_deref());
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let seq: i64 = tx.query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM artifact_groups WHERE project_id = ?1",
            [project_id],
            |row| row.get(0),
        )?;
        let id = format!("{GROUP_ID_PREFIX}-{seq}");
        let sort_order = match new.sort_order {
            Some(order) => order,
            None => tx.query_row(
                "SELECT COALESCE(MAX(sort_order), -1) + 1 FROM artifact_groups WHERE project_id = ?1",
                [project_id],
                |row| row.get(0),
            )?,
        };
        tx.execute(
            &format!(
                "INSERT INTO artifact_groups \
                 (project_id, id, seq, name, description, color, sort_order, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, {NOW_MS}, {NOW_MS})"
            ),
            params![project_id, id, seq, name, description, color, sort_order],
        )?;
        let group = read_group(&tx, project_id, &id)?
            .ok_or_else(|| DbError::ArtifactGroupNotFound(id.clone()))?;
        tx.commit()?;
        Ok(group)
    }

    pub fn update_artifact_group(
        &self,
        project_id: i64,
        id: &str,
        patch: ArtifactGroupPatch,
    ) -> Result<ArtifactGroup, DbError> {
        if patch.name.is_none()
            && patch.description.is_none()
            && patch.color.is_none()
            && patch.sort_order.is_none()
        {
            return Err(DbError::EmptyArtifactGroupPatch);
        }
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let current = read_group(&tx, project_id, id)?
            .ok_or_else(|| DbError::ArtifactGroupNotFound(id.to_string()))?;
        let name = match &patch.name {
            Some(name) => valid_group_name(name)?,
            None => current.name,
        };
        let description = patch.description.unwrap_or(current.description);
        check_group_length("descrição", &description, GROUP_DESC_MAX_CHARS)?;
        let color = match &patch.color {
            Some(raw) => normalize_color(Some(raw)),
            None => current.color,
        };
        let sort_order = patch.sort_order.unwrap_or(current.sort_order);
        tx.execute(
            &format!(
                "UPDATE artifact_groups SET name = ?3, description = ?4, color = ?5, sort_order = ?6, \
                 updated_at = MAX({NOW_MS}, updated_at + 1) WHERE project_id = ?1 AND id = ?2"
            ),
            params![project_id, id, name, description, color, sort_order],
        )?;
        let group = read_group(&tx, project_id, id)?
            .ok_or_else(|| DbError::ArtifactGroupNotFound(id.to_string()))?;
        tx.commit()?;
        Ok(group)
    }

    pub fn delete_artifact_group(&self, project_id: i64, id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        tx.execute(
            "UPDATE artifact_documents SET group_id = NULL WHERE project_id = ?1 AND group_id = ?2",
            params![project_id, id],
        )?;
        let removed = tx.execute(
            "DELETE FROM artifact_groups WHERE project_id = ?1 AND id = ?2",
            params![project_id, id],
        )?;
        if removed == 0 {
            return Err(DbError::ArtifactGroupNotFound(id.to_string()));
        }
        tx.commit()?;
        Ok(())
    }

    pub fn assign_artifacts_group(
        &self,
        project_id: i64,
        artifact_ids: &[String],
        group_id: Option<&str>,
    ) -> Result<usize, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let normalized_group = normalize_group_ref(&tx, project_id, group_id)?;
        let mut updated = 0usize;
        for artifact_id in artifact_ids {
            let trimmed = artifact_id.trim();
            if trimmed.is_empty() {
                continue;
            }
            updated += tx.execute(
                &format!(
                    "UPDATE artifact_documents SET group_id = ?3, \
                     updated_at = MAX({NOW_MS}, updated_at + 1) \
                     WHERE project_id = ?1 AND id = ?2"
                ),
                params![project_id, trimmed, normalized_group],
            )?;
        }
        tx.commit()?;
        Ok(updated)
    }
}

pub(super) fn normalize_group_ref(
    conn: &Connection,
    project_id: i64,
    raw: Option<&str>,
) -> Result<Option<String>, DbError> {
    let Some(trimmed) = raw.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    let exists: bool = conn
        .query_row(
            "SELECT 1 FROM artifact_groups WHERE project_id = ?1 AND id = ?2",
            params![project_id, trimmed],
            |_| Ok(true),
        )
        .optional()?
        .unwrap_or(false);
    if !exists {
        return Err(DbError::ArtifactGroupNotFound(trimmed.to_string()));
    }
    Ok(Some(trimmed.to_string()))
}

fn valid_group_name(name: &str) -> Result<String, DbError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(DbError::EmptyArtifactGroupName);
    }
    check_group_length("nome", trimmed, GROUP_NAME_MAX_CHARS)?;
    Ok(trimmed.to_string())
}

fn normalize_color(raw: Option<&str>) -> Option<String> {
    raw.map(str::trim)
        .filter(|text| !text.is_empty())
        .map(ToString::to_string)
}

fn check_group_length(field: &'static str, text: &str, max: usize) -> Result<(), DbError> {
    if text.chars().count() > max {
        return Err(DbError::ArtifactFieldTooLong { field, max });
    }
    Ok(())
}

fn read_group(
    conn: &Connection,
    project_id: i64,
    id: &str,
) -> Result<Option<ArtifactGroup>, DbError> {
    conn.query_row(
        &format!("SELECT {GROUP_COLUMNS} FROM artifact_groups WHERE project_id = ?1 AND id = ?2"),
        params![project_id, id],
        group_from_row,
    )
    .optional()
    .map_err(DbError::from)
}

fn group_from_row(row: &Row<'_>) -> rusqlite::Result<ArtifactGroup> {
    Ok(ArtifactGroup {
        id: row.get("id")?,
        name: row.get("name")?,
        description: row.get("description")?,
        color: row.get("color")?,
        sort_order: row.get("sort_order")?,
        created_at: row.get("created_at")?,
        updated_at: row.get("updated_at")?,
    })
}
