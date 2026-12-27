use std::collections::HashMap;

use rusqlite::params;

use super::memories::decode_memory_row;
use super::model::ProjectMemory;
use super::super::connection::Db;
use super::super::error::DbError;
use super::super::search::{fts_prefix_terms, MS_PER_DAY, RECENCY_HALF_LIFE_DAYS};

pub(super) const MEMORY_FTS_MIN_TERM_CHARS: usize = 3;
// Cada termo casado vale mais que fixar + recência juntos: relevância textual decide, o resto desempata.
pub(super) const RANK_TERM_MATCH: f64 = 2.0;
pub(super) const RANK_PINNED_BONUS: f64 = 1.0;
pub(super) const RANK_EDGE_FACTOR: f64 = 0.5;
impl Db {

    pub fn search_project_memories(
        &self,
        project_id: i64,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ProjectMemory>, DbError> {
        let terms = fts_prefix_terms(query, MEMORY_FTS_MIN_TERM_CHARS);
        if terms.is_empty() {
            return self.search_project_memories_by_substring(project_id, query, limit);
        }
        let ranked = self.rank_project_memories_fts(project_id, &terms)?;
        if ranked.is_empty() {
            return self.search_project_memories_by_substring(project_id, query, limit);
        }
        let strengths = self.memory_edge_strengths(project_id)?;
        let now_ms = chrono::Utc::now().timestamp_millis();
        let mut scored: Vec<(f64, ProjectMemory)> = ranked
            .into_iter()
            .map(|(relevance, mem)| {
                let age_days = ((now_ms - mem.updated_at).max(0) as f64) / MS_PER_DAY;
                let recency = 1.0 / (1.0 + age_days / RECENCY_HALF_LIFE_DAYS);
                let pinned = if mem.pinned { RANK_PINNED_BONUS } else { 0.0 };
                let edges = strengths.get(&mem.id).copied().unwrap_or(0.0);
                (relevance + pinned + recency + RANK_EDGE_FACTOR * edges.ln_1p(), mem)
            })
            .collect();
        scored.sort_by(|a, b| b.0.total_cmp(&a.0));
        Ok(scored.into_iter().take(limit).map(|(_, m)| m).collect())
    }

    // Uma consulta por termo: em projetos com poucas memórias o idf do bm25 tende a zero, então quantos termos
    // casam (via tokenizer do FTS, que ignora acentos) é o que separa relevância de ruído.
    pub(super) fn rank_project_memories_fts(
        &self,
        project_id: i64,
        terms: &[String],
    ) -> Result<Vec<(f64, ProjectMemory)>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT m.id, m.project_id, m.fact, m.source, m.origin_type, m.pinned, m.author, \
                    m.valid_from, m.valid_until, m.superseded_by, m.wing, m.room, m.created_at, m.updated_at, m.category, \
                    -bm25(search_memories_fts, 8.0, 3.0) \
             FROM search_memories_fts f \
             JOIN project_memories m ON m.rowid = f.rowid \
             WHERE search_memories_fts MATCH ?1 AND m.project_id = ?2 \
               AND m.valid_until IS NULL AND m.superseded_by IS NULL",
        )?;
        let mut by_id: HashMap<String, (f64, ProjectMemory)> = HashMap::new();
        for term in terms {
            let rows = stmt.query_map(params![term, project_id], |row| {
                Ok((row.get::<_, f64>(15)?, decode_memory_row(row)?))
            })?;
            for row in rows {
                let (bm25, mem) = row?;
                let entry = by_id.entry(mem.id.clone()).or_insert((0.0, mem));
                entry.0 += RANK_TERM_MATCH + bm25;
            }
        }
        Ok(by_id.into_values().collect())
    }

    // FTS não cobre o que não é token do fato (autor, ala, sala) nem consultas só de termos curtos.
    pub(super) fn search_project_memories_by_substring(
        &self,
        project_id: i64,
        query: &str,
        limit: usize,
    ) -> Result<Vec<ProjectMemory>, DbError> {
        let needle = query.trim().to_lowercase();
        let all: Vec<ProjectMemory> = self
            .list_project_memories(project_id)?
            .into_iter()
            .filter(|m| m.is_active())
            .collect();
        if needle.is_empty() {
            return Ok(all.into_iter().take(limit).collect());
        }
        let terms: Vec<&str> = needle.split_whitespace().filter(|t| !t.is_empty()).collect();
        let mut scored: Vec<(usize, ProjectMemory)> = all
            .into_iter()
            .filter_map(|mem| {
                let hay = format!(
                    "{} {} {} {} {} {}",
                    mem.fact.to_lowercase(),
                    mem.source.to_lowercase(),
                    mem.origin_type.as_str(),
                    mem.author.as_deref().unwrap_or("").to_lowercase(),
                    mem.wing.as_deref().unwrap_or("").to_lowercase(),
                    mem.room.as_deref().unwrap_or("").to_lowercase(),
                );
                let hits = terms.iter().filter(|t| hay.contains(*t)).count();
                if hits > 0 {
                    Some((hits + if mem.pinned { 2 } else { 0 }, mem))
                } else {
                    None
                }
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0));
        Ok(scored.into_iter().take(limit).map(|(_, m)| m).collect())
    }
}
