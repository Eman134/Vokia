use rusqlite::{params, OptionalExtension};

use super::usage::{memory_node_id, ContextUsage};
use super::category::{category_or_infer, MemoryCategory};
use super::model::{MemoryOriginType, NewProjectMemory, ProjectMemory};
use super::super::connection::Db;
use super::super::error::DbError;

pub fn infer_wing_and_room(source: &str, fact: &str) -> (String, String) {
    let src_l = source.trim().to_ascii_lowercase();
    let fact_l = fact.to_ascii_lowercase();
    let wing = if fact_l.contains("src-tauri")
        || fact_l.contains(".rs")
        || fact_l.contains("sqlite")
        || fact_l.contains("rust")
    {
        "backend"
    } else if fact_l.contains(".vue")
        || fact_l.contains(".ts")
        || fact_l.contains("css")
        || fact_l.contains("frontend")
    {
        "frontend"
    } else if src_l == "macro" || src_l == "arquitetura" || fact_l.contains("arquitetura") {
        "arquitetura"
    } else if fact_l.contains("orquestra") || fact_l.contains("deleg") || fact_l.contains("triagem") {
        "orquestracao"
    } else {
        "geral"
    };
    let room = if src_l == "mapa-arquivos" || fact_l.contains("arquivo") || fact_l.contains("src/") {
        "mapa-arquivos"
    } else if src_l == "macro" || src_l == "arquitetura" {
        "decisoes"
    } else if src_l == "convencao" || fact_l.contains("padrão") || fact_l.contains("sempre") {
        "convencoes"
    } else {
        "notas"
    };
    (wing.to_string(), room.to_string())
}

pub(super) fn decode_memory_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ProjectMemory> {
    let origin_raw: String = row.get(4)?;
    let pinned_int: i64 = row.get(5)?;
    let fact: String = row.get(2)?;
    let source: String = row.get(3)?;
    let category_raw: Option<String> = row.get(14)?;
    Ok(ProjectMemory {
        id: row.get(0)?,
        project_id: row.get(1)?,
        category: category_or_infer(category_raw.as_deref(), &source, &fact),
        usage: ContextUsage::default(),
        fact,
        source,
        origin_type: MemoryOriginType::parse(&origin_raw),
        pinned: pinned_int != 0,
        author: row.get(6)?,
        valid_from: row.get(7)?,
        valid_until: row.get(8)?,
        superseded_by: row.get(9)?,
        wing: row.get(10)?,
        room: row.get(11)?,
        created_at: row.get(12)?,
        updated_at: row.get(13)?,
    })
}
impl Db {

    pub fn list_project_memories(&self, project_id: i64) -> Result<Vec<ProjectMemory>, DbError> {
        let mut memories = {
            let conn = self.read_conn()?;
            let mut stmt = conn.prepare_cached(
                "SELECT id, project_id, fact, source, origin_type, pinned, author, \
                        valid_from, valid_until, superseded_by, wing, room, created_at, updated_at, category \
                 FROM project_memories \
                 WHERE project_id = ?1 \
                 ORDER BY (valid_until IS NOT NULL) ASC, pinned DESC, updated_at DESC, id ASC",
            )?;
            let rows = stmt.query_map([project_id], decode_memory_row)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(DbError::from)?
        };
        let usage = self.context_usage(project_id)?;
        for memory in &mut memories {
            memory.usage = usage.get(&memory_node_id(&memory.id)).copied().unwrap_or_default();
        }
        Ok(memories)
    }

    pub fn get_project_memory(
        &self,
        project_id: i64,
        memory_id: &str,
    ) -> Result<Option<ProjectMemory>, DbError> {
        let conn = self.read_conn()?;
        conn.query_row(
            "SELECT id, project_id, fact, source, origin_type, pinned, author, \
                    valid_from, valid_until, superseded_by, wing, room, created_at, updated_at, category \
             FROM project_memories \
             WHERE project_id = ?1 AND id = ?2",
            params![project_id, memory_id],
            decode_memory_row,
        )
        .optional()
        .map_err(DbError::from)
    }

    pub fn insert_project_memory(&self, mem: &NewProjectMemory<'_>) -> Result<(), DbError> {
        let (wing, room) = infer_wing_and_room(mem.source, mem.fact);
        let category = mem.category.unwrap_or_else(|| MemoryCategory::infer(mem.source, mem.fact));
        let conn = self.conn()?;
        let inserted = conn.execute(
            "INSERT INTO project_memories \
                (id, project_id, fact, source, origin_type, pinned, author, \
                 valid_from, valid_until, superseded_by, wing, room, created_at, updated_at, category) \
             SELECT ?1, id, ?3, ?4, ?5, ?6, ?7, ?8, NULL, NULL, ?9, ?10, ?8, ?8, ?11 FROM projects WHERE id = ?2",
            params![
                mem.id,
                mem.project_id,
                mem.fact,
                mem.source,
                mem.origin_type.as_str(),
                if mem.pinned { 1 } else { 0 },
                mem.author,
                mem.now_ms,
                wing,
                room,
                category.as_str(),
            ],
        )?;
        if inserted == 0 {
            return Err(DbError::ProjectNotFound(mem.project_id));
        }
        Ok(())
    }

    pub fn set_memory_palace_location(
        &self,
        project_id: i64,
        memory_id: &str,
        wing: Option<&str>,
        room: Option<&str>,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE project_memories SET wing = COALESCE(?3, wing), room = COALESCE(?4, room) \
             WHERE project_id = ?1 AND id = ?2",
            params![project_id, memory_id, wing, room],
        )?;
        Ok(())
    }

    pub fn touch_project_memory(
        &self,
        project_id: i64,
        memory_id: &str,
        now_ms: i64,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE project_memories SET updated_at = ?3 WHERE project_id = ?1 AND id = ?2",
            params![project_id, memory_id, now_ms],
        )?;
        Ok(())
    }

    pub fn supersede_project_memory(
        &self,
        project_id: i64,
        old_id: &str,
        new_id: &str,
        now_ms: i64,
    ) -> Result<bool, DbError> {
        let conn = self.conn()?;
        let updated = conn.execute(
            "UPDATE project_memories \
             SET valid_until = ?3, superseded_by = ?4, updated_at = ?3 \
             WHERE project_id = ?1 AND id = ?2 AND valid_until IS NULL",
            params![project_id, old_id, now_ms, new_id],
        )?;
        if updated > 0 {
            let old_node = format!("memory:{old_id}");
            let _ = conn.execute(
                "UPDATE memory_edges SET valid_until = ?3 \
                 WHERE project_id = ?1 AND valid_until IS NULL \
                   AND relation <> 'superseded_by' \
                   AND (source_node = ?2 OR target_node = ?2)",
                params![project_id, old_node, now_ms],
            );
            let _ = conn.execute(
                "INSERT INTO memory_edges (project_id, source_node, target_node, relation, weight, created_at) \
                 VALUES (?1, ?2, ?3, 'superseded_by', 1, ?4) \
                 ON CONFLICT(project_id, source_node, target_node, relation) DO UPDATE SET weight = weight + 1",
                params![project_id, old_node, format!("memory:{new_id}"), now_ms],
            );
        }
        Ok(updated > 0)
    }

    pub fn record_orchestration_event(
        &self,
        project_id: i64,
        event_type: &str,
        agent: Option<&str>,
        item_id: Option<&str>,
        payload_json: &str,
        now_ms: i64,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO orchestration_events (project_id, event_type, agent, item_id, payload_json, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![project_id, event_type, agent, item_id, payload_json, now_ms],
        )?;
        Ok(())
    }

    /// Updates a memory only if it was NOT created or pinned manually by the user.
    /// Returns `Ok(true)` if updated, `Ok(false)` if protected or not found.
    pub fn update_project_memory_guarded(
        &self,
        project_id: i64,
        memory_id: &str,
        new_fact: &str,
        source: &str,
        now_ms: i64,
    ) -> Result<bool, DbError> {
        let Some(existing) = self.get_project_memory(project_id, memory_id)? else {
            return Ok(false);
        };
        if existing.is_protected() {
            return Ok(false);
        }
        let conn = self.conn()?;
        let updated = conn.execute(
            "UPDATE project_memories \
             SET fact = ?3, source = ?4, updated_at = ?5 \
             WHERE project_id = ?1 AND id = ?2 AND pinned = 0 AND origin_type NOT IN ('manual','pinned')",
            params![project_id, memory_id, new_fact, source, now_ms],
        )?;
        Ok(updated > 0)
    }

    /// Deletes a memory only if it was NOT created or pinned manually by the user.
    /// Returns `Ok(true)` if deleted, `Ok(false)` if protected or not found.
    pub fn delete_project_memory_guarded(
        &self,
        project_id: i64,
        memory_id: &str,
    ) -> Result<bool, DbError> {
        let Some(existing) = self.get_project_memory(project_id, memory_id)? else {
            return Ok(false);
        };
        if existing.is_protected() {
            return Ok(false);
        }
        let conn = self.conn()?;
        let deleted = conn.execute(
            "DELETE FROM project_memories \
             WHERE project_id = ?1 AND id = ?2 AND pinned = 0 AND origin_type NOT IN ('manual','pinned')",
            params![project_id, memory_id],
        )?;
        drop(conn);
        if deleted > 0 {
            let _ = self.delete_memory_edges_for_memory(project_id, memory_id);
            self.delete_memory_evidence(project_id, memory_id)?;
        }
        Ok(deleted > 0)
    }

    pub fn forget_project_memory(
        &self,
        project_id: i64,
        memory_id: &str,
    ) -> Result<bool, DbError> {
        let conn = self.conn()?;
        let deleted = conn.execute(
            "DELETE FROM project_memories WHERE project_id = ?1 AND id = ?2",
            params![project_id, memory_id],
        )?;
        drop(conn);
        if deleted > 0 {
            let _ = self.delete_memory_edges_for_memory(project_id, memory_id);
            self.delete_memory_evidence(project_id, memory_id)?;
        }
        Ok(deleted > 0)
    }

    fn delete_memory_edges_for_memory(
        &self,
        project_id: i64,
        memory_id: &str,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        let node = format!("memory:{memory_id}");
        conn.execute(
            "DELETE FROM memory_edges WHERE project_id = ?1 AND (source_node = ?2 OR target_node = ?2)",
            params![project_id, node],
        )?;
        Ok(())
    }
}
