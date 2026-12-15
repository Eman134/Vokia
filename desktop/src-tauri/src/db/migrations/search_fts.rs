use rusqlite::Transaction;

use super::columns::table_exists;
use super::search_sql::{SEARCH_ARTIFACTS_BACKFILL_SQL, SEARCH_ARTIFACTS_FTS_SQL, SEARCH_CARDS_BACKFILL_SQL, SEARCH_CARDS_FTS_SQL, SEARCH_MEMORIES_BACKFILL_SQL, SEARCH_MEMORIES_FTS_SQL, SEARCH_MESSAGES_BACKFILL_SQL, SEARCH_MESSAGES_FTS_SQL, SEARCH_PLANS_BACKFILL_SQL, SEARCH_PLANS_FTS_SQL, SEARCH_PROJECTS_BACKFILL_SQL, SEARCH_PROJECTS_FTS_SQL};

pub(super) fn ensure_fts_index(
    tx: &Transaction,
    table_name: &str,
    schema_and_triggers: &str,
    backfill_sql: &str,
) -> rusqlite::Result<()> {
    let existed = table_exists(tx, table_name)?;
    tx.execute_batch(schema_and_triggers)?;
    if !existed {
        tx.execute_batch(backfill_sql)?;
    }
    Ok(())
}

pub(super) fn migrate_search_fts(tx: &Transaction) -> rusqlite::Result<()> {
    ensure_fts_index(
        tx,
        "search_projects_fts",
        SEARCH_PROJECTS_FTS_SQL,
        SEARCH_PROJECTS_BACKFILL_SQL,
    )?;
    ensure_fts_index(
        tx,
        "search_cards_fts",
        SEARCH_CARDS_FTS_SQL,
        SEARCH_CARDS_BACKFILL_SQL,
    )?;
    ensure_fts_index(
        tx,
        "search_messages_fts",
        SEARCH_MESSAGES_FTS_SQL,
        SEARCH_MESSAGES_BACKFILL_SQL,
    )?;
    ensure_fts_index(
        tx,
        "search_plans_fts",
        SEARCH_PLANS_FTS_SQL,
        SEARCH_PLANS_BACKFILL_SQL,
    )?;
    ensure_fts_index(
        tx,
        "search_artifacts_fts",
        SEARCH_ARTIFACTS_FTS_SQL,
        SEARCH_ARTIFACTS_BACKFILL_SQL,
    )?;
    ensure_fts_index(
        tx,
        "search_memories_fts",
        SEARCH_MEMORIES_FTS_SQL,
        SEARCH_MEMORIES_BACKFILL_SQL,
    )?;
    Ok(())
}
