use std::collections::HashMap;

use rusqlite::{params, Transaction};

use super::learning_schema::MEMORY_EVIDENCE_SCHEMA;
use crate::commands::learning::normalize_graph_path_for_project;

// Saneamento único do grafo de memória e do escopo de mensagens em bancos já existentes:
// 1. garante a tabela memory_evidence;
// 2. ancora mensagens legadas sem canal nem card no #geral (channel_id = 0);
// 3. faz backfill de category em project_memories legadas a partir de source;
// 4. remove arestas órfãs e expira arestas ligadas a memórias inativas;
// 5. normaliza nós file:* (remove prefixos de ação, worktrees temporárias e caminhos absolutos).
pub(super) fn migrate_v53_memory_graph_and_message_scope_hygiene(
    tx: &Transaction,
) -> rusqlite::Result<()> {
    tx.execute_batch(MEMORY_EVIDENCE_SCHEMA)?;
    anchor_orphan_messages(tx)?;
    backfill_memory_categories(tx)?;
    prune_stale_memory_edges(tx)?;
    normalize_file_edges(tx)?;
    Ok(())
}

fn anchor_orphan_messages(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute(
        "UPDATE messages SET channel_id = 0 WHERE channel_id IS NULL AND item_id IS NULL",
        [],
    )?;
    Ok(())
}

fn backfill_memory_categories(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "UPDATE project_memories
         SET category = CASE lower(trim(source))
             WHEN 'decisao' THEN 'decision'
             WHEN 'decisão' THEN 'decision'
             WHEN 'decision' THEN 'decision'
             WHEN 'arquitetura' THEN 'architecture'
             WHEN 'architecture' THEN 'architecture'
             WHEN 'mapa-arquivos' THEN 'architecture'
             WHEN 'macro' THEN 'architecture'
             WHEN 'pitfall' THEN 'pitfall'
             WHEN 'armadilha' THEN 'pitfall'
             WHEN 'preference' THEN 'preference'
             WHEN 'preferencia' THEN 'preference'
             WHEN 'preferência' THEN 'preference'
             ELSE 'domain'
         END
         WHERE category IS NULL;",
    )
}

fn prune_stale_memory_edges(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "DELETE FROM memory_edges
         WHERE (source_node LIKE 'memory:%'
                AND NOT EXISTS (
                    SELECT 1 FROM project_memories pm
                    WHERE pm.project_id = memory_edges.project_id
                      AND 'memory:' || pm.id = memory_edges.source_node
                ))
            OR (target_node LIKE 'memory:%'
                AND NOT EXISTS (
                    SELECT 1 FROM project_memories pm
                    WHERE pm.project_id = memory_edges.project_id
                      AND 'memory:' || pm.id = memory_edges.target_node
                ));

         UPDATE memory_edges
         SET valid_until = COALESCE(valid_until, created_at)
         WHERE valid_until IS NULL
           AND relation <> 'superseded_by'
           AND (
               EXISTS (
                   SELECT 1 FROM project_memories pm
                   WHERE pm.project_id = memory_edges.project_id
                     AND 'memory:' || pm.id = memory_edges.source_node
                     AND (pm.valid_until IS NOT NULL OR pm.superseded_by IS NOT NULL)
               )
               OR EXISTS (
                   SELECT 1 FROM project_memories pm
                   WHERE pm.project_id = memory_edges.project_id
                     AND 'memory:' || pm.id = memory_edges.target_node
                     AND (pm.valid_until IS NOT NULL OR pm.superseded_by IS NOT NULL)
               )
           );",
    )
}

fn normalize_file_edges(tx: &Transaction) -> rusqlite::Result<()> {
    let mut project_roots: HashMap<i64, String> = HashMap::new();
    {
        let mut stmt = tx.prepare("SELECT id, path FROM projects")?;
        let rows = stmt.query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?)))?;
        for row in rows {
            let (id, path) = row?;
            project_roots.insert(id, path);
        }
    }

    let mut edges: Vec<(i64, i64, String, String, String, i64, f64)> = Vec::new();
    {
        let mut stmt = tx.prepare(
            "SELECT id, project_id, source_node, target_node, relation, weight, confidence \
             FROM memory_edges \
             WHERE source_node LIKE 'file:%' OR target_node LIKE 'file:%'",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok((
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
                row.get(5)?,
                row.get(6)?,
            ))
        })?;
        for row in rows {
            edges.push(row?);
        }
    }

    for (id, project_id, source_node, target_node, relation, weight, confidence) in edges {
        let root = project_roots.get(&project_id).map(String::as_str);
        let new_source = normalize_node(&source_node, root);
        let new_target = normalize_node(&target_node, root);
        let (Some(ns), Some(nt)) = (new_source, new_target) else {
            tx.execute("DELETE FROM memory_edges WHERE id = ?1", [id])?;
            continue;
        };
        if ns == source_node && nt == target_node {
            continue;
        }
        let existing: Option<i64> = tx
            .query_row(
                "SELECT id FROM memory_edges \
                 WHERE project_id = ?1 AND source_node = ?2 AND target_node = ?3 AND relation = ?4 AND id <> ?5",
                params![project_id, ns, nt, relation, id],
                |row| row.get(0),
            )
            .ok();
        if let Some(keep_id) = existing {
            tx.execute(
                "UPDATE memory_edges SET weight = weight + ?2, confidence = MAX(confidence, ?3) WHERE id = ?1",
                params![keep_id, weight, confidence],
            )?;
            tx.execute("DELETE FROM memory_edges WHERE id = ?1", [id])?;
        } else {
            tx.execute(
                "UPDATE memory_edges SET source_node = ?2, target_node = ?3 WHERE id = ?1",
                params![id, ns, nt],
            )?;
        }
    }
    Ok(())
}

fn normalize_node(node: &str, project_root: Option<&str>) -> Option<String> {
    let Some(raw_path) = node.strip_prefix("file:") else {
        return Some(node.to_string());
    };
    normalize_graph_path_for_project(raw_path, project_root).map(|p| format!("file:{p}"))
}

pub(super) fn migrate_v58_memory_edges_by_target(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch(
        "CREATE INDEX IF NOT EXISTS memory_edges_by_target ON memory_edges(project_id, target_node);",
    )
}
