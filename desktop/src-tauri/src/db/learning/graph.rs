use std::collections::HashMap;

use rusqlite::params;

use super::model::{MemoryEdge, MemoryEvidence};
use super::super::connection::Db;
use super::super::error::DbError;

pub(super) const MEMORY_EDGES_LIMIT: i64 = 200;
impl Db {
    pub fn upsert_memory_edge(
        &self,
        project_id: i64,
        source_node: &str,
        target_node: &str,
        relation: &str,
        confidence: f64,
        now_ms: i64,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO memory_edges (project_id, source_node, target_node, relation, weight, confidence, created_at) \
             VALUES (?1, ?2, ?3, ?4, 1, ?5, ?6) \
             ON CONFLICT(project_id, source_node, target_node, relation) DO UPDATE SET \
                weight = weight + 1, confidence = MAX(confidence, excluded.confidence)",
            params![project_id, source_node, target_node, relation, confidence, now_ms],
        )?;
        Ok(())
    }

    pub fn list_memory_edges(&self, project_id: i64) -> Result<Vec<MemoryEdge>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT source_node, target_node, relation, weight, confidence \
             FROM memory_edges \
             WHERE project_id = ?1 AND valid_until IS NULL \
             ORDER BY weight * confidence DESC, id DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![project_id, MEMORY_EDGES_LIMIT], |row| {
            Ok(MemoryEdge {
                source_node: row.get(0)?,
                target_node: row.get(1)?,
                relation: row.get(2)?,
                weight: row.get(3)?,
                confidence: row.get(4)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub(super) fn memory_edge_strengths(&self, project_id: i64) -> Result<HashMap<String, f64>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT source_node, SUM(weight * confidence) FROM memory_edges \
             WHERE project_id = ?1 AND valid_until IS NULL AND source_node LIKE 'memory:%' \
             GROUP BY source_node",
        )?;
        let rows = stmt.query_map([project_id], |row| {
            let node: String = row.get(0)?;
            Ok((node.trim_start_matches("memory:").to_string(), row.get::<_, f64>(1)?))
        })?;
        rows.collect::<rusqlite::Result<HashMap<_, _>>>()
            .map_err(DbError::from)
    }

    pub fn record_memory_evidence(
        &self,
        project_id: i64,
        evidence: &MemoryEvidence,
        now_ms: i64,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO memory_evidence (project_id, memory_id, path, content_hash, recorded_at) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(project_id, memory_id, path) DO UPDATE SET \
                content_hash = excluded.content_hash, recorded_at = excluded.recorded_at",
            params![project_id, evidence.memory_id, evidence.path, evidence.content_hash, now_ms],
        )?;
        Ok(())
    }

    pub fn list_memory_evidence(&self, project_id: i64) -> Result<Vec<MemoryEvidence>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT memory_id, path, content_hash FROM memory_evidence \
             WHERE project_id = ?1 ORDER BY memory_id, path",
        )?;
        let rows = stmt.query_map([project_id], |row| {
            Ok(MemoryEvidence {
                memory_id: row.get(0)?,
                path: row.get(1)?,
                content_hash: row.get(2)?,
            })
        })?;
        rows.collect::<rusqlite::Result<Vec<_>>>()
            .map_err(DbError::from)
    }

    pub(super) fn delete_memory_evidence(&self, project_id: i64, memory_id: &str) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "DELETE FROM memory_evidence WHERE project_id = ?1 AND memory_id = ?2",
            params![project_id, memory_id],
        )?;
        Ok(())
    }
}
