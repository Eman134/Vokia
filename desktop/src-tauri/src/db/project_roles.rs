use rusqlite::{params, OptionalExtension};

use crate::agents::{name_key, ROLE_MAX_CHARS, ROLE_MIN_CHARS};
use crate::roles::{Role, RoleDraft, RoleEdit};

use super::connection::Db;
use super::error::DbError;
use super::orchestration::ensure_project;

const DESCRIPTION_MAX_CHARS: usize = 500;
const INSTRUCTIONS_MAX_CHARS: usize = 4000;
const FALLBACK_ID: &str = "papel";

fn validate_role_name(raw: &str) -> Result<String, DbError> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if len < ROLE_MIN_CHARS || len > ROLE_MAX_CHARS || trimmed.contains(['\n', '\r']) {
        return Err(DbError::InvalidAgent(format!(
            "Nome de papel inválido: use de {ROLE_MIN_CHARS} a {ROLE_MAX_CHARS} caracteres, sem quebra de linha."
        )));
    }
    Ok(trimmed.to_string())
}

fn validate_role_fields(description: &str, instructions: &str) -> Result<(String, String), DbError> {
    let desc = description.trim();
    if desc.chars().count() > DESCRIPTION_MAX_CHARS {
        return Err(DbError::InvalidAgent(format!(
            "A descrição do papel passa de {DESCRIPTION_MAX_CHARS} caracteres."
        )));
    }
    let instr = instructions.trim();
    if instr.chars().count() > INSTRUCTIONS_MAX_CHARS {
        return Err(DbError::InvalidAgent(format!(
            "As instruções do papel passam de {INSTRUCTIONS_MAX_CHARS} caracteres."
        )));
    }
    Ok((desc.to_string(), instr.to_string()))
}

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

    pub fn create_project_role(&self, project_id: i64, draft: &RoleDraft) -> Result<Role, DbError> {
        let name = validate_role_name(&draft.name)?;
        let (description, instructions) = validate_role_fields(&draft.description, &draft.instructions)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let existing = tx
            .prepare("SELECT name FROM project_roles WHERE project_id = ?1")?
            .query_map([project_id], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        if existing.iter().any(|n| name_key(n) == name_key(&name)) {
            return Err(DbError::InvalidAgent(format!("Já existe um papel chamado {name}.")));
        }
        let id = unique_role_id(&tx, project_id, &role_slug(&name))?;
        tx.execute(
            "INSERT INTO project_roles (project_id, id, name, description, instructions) \
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![project_id, id, name, description, instructions],
        )?;
        tx.commit()?;
        Ok(Role {
            id,
            name,
            description,
            instructions,
        })
    }

    pub fn update_project_role(
        &self,
        project_id: i64,
        role_id: &str,
        edit: &RoleEdit,
    ) -> Result<Role, DbError> {
        let (description, instructions) = validate_role_fields(&edit.description, &edit.instructions)?;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let current_name: String = tx
            .query_row(
                "SELECT name FROM project_roles WHERE project_id = ?1 AND id = ?2",
                params![project_id, role_id],
                |row| row.get(0),
            )
            .optional()?
            .ok_or_else(|| DbError::InvalidAgent(format!("O papel {role_id} não existe.")))?;
        let name = match &edit.name {
            Some(new_name) => {
                let validated = validate_role_name(new_name)?;
                let existing = tx
                    .prepare("SELECT id, name FROM project_roles WHERE project_id = ?1")?
                    .query_map([project_id], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?
                    .collect::<Result<Vec<_>, _>>()?;
                if existing
                    .iter()
                    .any(|(id, n)| id != role_id && name_key(n) == name_key(&validated))
                {
                    return Err(DbError::InvalidAgent(format!(
                        "Já existe um papel chamado {validated}."
                    )));
                }
                validated
            }
            None => current_name,
        };
        tx.execute(
            "UPDATE project_roles SET name = ?3, description = ?4, instructions = ?5, \
             updated_at = CAST(unixepoch('subsec') * 1000 AS INTEGER) \
             WHERE project_id = ?1 AND id = ?2",
            params![project_id, role_id, name, description, instructions],
        )?;
        tx.commit()?;
        Ok(Role {
            id: role_id.to_string(),
            name,
            description,
            instructions,
        })
    }

    pub fn delete_project_role(&self, project_id: i64, role_id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        ensure_project(&tx, project_id)?;
        let used_by: Vec<String> = tx
            .prepare("SELECT name FROM project_agents WHERE project_id = ?1 AND role_id = ?2")?
            .query_map(params![project_id, role_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        if !used_by.is_empty() {
            return Err(DbError::InvalidAgent(format!(
                "O papel {role_id} está em uso por {}; troque o papel desses agentes antes de excluir.",
                used_by.join(", ")
            )));
        }
        let changed = tx.execute(
            "DELETE FROM project_roles WHERE project_id = ?1 AND id = ?2",
            params![project_id, role_id],
        )?;
        if changed == 0 {
            return Err(DbError::InvalidAgent(format!("O papel {role_id} não existe.")));
        }
        tx.commit()?;
        Ok(())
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

    pub fn upsert_project_role(&self, project_id: i64, role: &Role) -> Result<(), DbError> {
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        conn.execute(
            "INSERT INTO project_roles (project_id, id, name, description, instructions) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (project_id, id) DO UPDATE SET \
               name = excluded.name, description = excluded.description, \
               instructions = excluded.instructions, \
               updated_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)",
            params![project_id, role.id, role.name, role.description, role.instructions],
        )?;
        Ok(())
    }
}
