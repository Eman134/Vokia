use rusqlite::Transaction;

use super::columns::ensure_column;
use super::search_fts::ensure_fts_index;
use super::search_sql::{SEARCH_ARTIFACTS_BACKFILL_SQL, SEARCH_ARTIFACTS_FTS_SQL};
use super::table_schemas::ARTIFACT_DOCUMENTS_SCHEMA;

// O SQLite não altera um CHECK: a tabela é recriada com o esquema atual e o índice de busca refeito.
pub(super) fn rebuild_artifact_documents(tx: &Transaction) -> rusqlite::Result<()> {
    tx.execute_batch("ALTER TABLE artifact_documents RENAME TO artifact_documents_rebuild_legacy;")?;
    tx.execute_batch(ARTIFACT_DOCUMENTS_SCHEMA)?;
    ensure_column(tx, "artifact_documents", "file_path", "TEXT")?;
    ensure_column(tx, "artifact_documents", "item_id", "TEXT")?;
    ensure_column(tx, "artifact_documents", "execution_id", "INTEGER")?;
    ensure_column(tx, "artifact_documents", "group_id", "TEXT")?;
    ensure_column(tx, "artifact_documents", "archived_at", "INTEGER")?;
    ensure_column(tx, "artifact_documents", "tabs", "TEXT NOT NULL DEFAULT '[]'")?;
    tx.execute_batch(
        "INSERT INTO artifact_documents
         (project_id, id, kind, seq, title, summary, body, file_path, tags, tabs, author, item_id, execution_id, group_id, archived_at, created_at, updated_at)
         SELECT project_id, id, kind, seq, title, summary, body, file_path, tags, tabs, author, item_id, execution_id, group_id, archived_at, created_at, updated_at
         FROM artifact_documents_rebuild_legacy;
         DROP TABLE artifact_documents_rebuild_legacy;
         CREATE INDEX IF NOT EXISTS artifact_documents_by_item ON artifact_documents(project_id, item_id);
         DROP TABLE IF EXISTS search_artifacts_fts;",
    )?;
    ensure_fts_index(tx, "search_artifacts_fts", SEARCH_ARTIFACTS_FTS_SQL, SEARCH_ARTIFACTS_BACKFILL_SQL)
}

pub(super) fn migrate_v55_link_artifacts(tx: &Transaction) -> rusqlite::Result<()> {
    let sql: String = tx.query_row(
        "SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'artifact_documents'",
        [],
        |row| row.get(0),
    )?;
    if !sql.contains("'link'") {
        rebuild_artifact_documents(tx)?;
    }
    ensure_column(tx, "artifact_documents", "source_url", "TEXT")?;
    ensure_column(tx, "artifact_documents", "extraction_error", "TEXT")
}
