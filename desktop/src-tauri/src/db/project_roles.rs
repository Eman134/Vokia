use rusqlite::{params, OptionalExtension};

use crate::roles::Role;

use super::connection::Db;
use super::error::DbError;
use super::orchestration::ensure_project;

const FALLBACK_ID: &str = "papel";

pub(crate) fn role_slug(name: &str) -> String {
    let mut slug = String::new();
    let mut prev_hyphen = true;
    for ch in name.trim().chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            slug.push(lower);
            prev_hyphen = false;
        } else if !prev_hyphen {
            slug.push('-');
            prev_hyphen = true;
        }
    }
    while slug.ends_with('-') {
        slug.pop();
    }
    if slug.is_empty() {
        FALLBACK_ID.to_string()
    } else {
        slug
    }
}

pub(in crate::db) fn unique_role_id(
    conn: &rusqlite::Connection,
    project_id: i64,
    base: &str,
) -> Result<String, DbError> {
    let exists = |candidate: &str| -> Result<bool, DbError> {
        Ok(conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM project_roles WHERE project_id = ?1 AND id = ?2)",
            params![project_id, candidate],
            |row| row.get(0),
        )?)
    };
    if !exists(base)? {
        return Ok(base.to_string());
    }
    for n in 2..=999 {
        let candidate = format!("{base}-{n}");
        if !exists(&candidate)? {
            return Ok(candidate);
        }
    }
    Ok(format!("{base}-copy"))
}

impl Db {
    pub fn list_project_roles(&self, project_id: i64) -> Result<Vec<Role>, DbError> {
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        let mut stmt = conn.prepare(
            "SELECT id, name, description, instructions FROM project_roles \
             WHERE project_id = ?1 ORDER BY lower(name), id",
        )?;
        let rows = stmt.query_map([project_id], |row| {
            Ok(Role {
                id: row.get(0)?,
                name: row.get(1)?,
                description: row.get(2)?,
                instructions: row.get(3)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn read_project_role(&self, project_id: i64, role_id: &str) -> Result<Option<Role>, DbError> {
        let conn = self.conn()?;
        Ok(conn
            .query_row(
                "SELECT id, name, description, instructions FROM project_roles \
                 WHERE project_id = ?1 AND id = ?2",
                params![project_id, role_id],
                |row| {
                    Ok(Role {
                        id: row.get(0)?,
                        name: row.get(1)?,
                        description: row.get(2)?,
                        instructions: row.get(3)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn seed_project_roles_if_empty(
        &self,
        project_id: i64,
        roles: &[Role],
    ) -> Result<usize, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let count: i64 = tx.query_row(
            "SELECT COUNT(1) FROM project_roles WHERE project_id = ?1",
            [project_id],
            |row| row.get(0),
        )?;
        if count > 0 {
            return Ok(0);
        }
        let mut inserted = 0;
        for role in roles {
            tx.execute(
                "INSERT OR IGNORE INTO project_roles (project_id, id, name, description, instructions) \
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![project_id, role.id, role.name, role.description, role.instructions],
            )?;
            inserted += 1;
        }
        tx.commit()?;
        Ok(inserted)
    }
}
