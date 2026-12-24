use rusqlite::Transaction;

// Texto extra pesquisável: a origem do link e as abas além da principal, que repete o corpo.
const EXTRA_TEXT_SQL: &str = "COALESCE({row}source_url, '') || ' ' || COALESCE((
    SELECT group_concat(COALESCE(json_extract(tab.value, '$.title'), '') || ' ' || COALESCE(json_extract(tab.value, '$.body'), ''), ' ')
    FROM json_each(CASE WHEN json_valid({row}tabs) THEN {row}tabs ELSE '[]' END) AS tab
    WHERE tab.key > 0
), '')";

fn columns_sql(row: &str) -> String {
    let extra = EXTRA_TEXT_SQL.replace("{row}", row);
    format!(
        "{row}rowid,
         COALESCE({row}title, ''),
         COALESCE({row}summary, ''),
         COALESCE({row}body, '') || ' ' || {extra},
         trim(replace(replace(replace(replace(COALESCE({row}tags, ''), '[', ' '), ']', ' '), '\"', ' '), ',', ' '))"
    )
}

pub(super) fn migrate_v56_artifact_search_tabs(tx: &Transaction) -> rusqlite::Result<()> {
    let insert = "INSERT INTO search_artifacts_fts(rowid, title, summary, body, tags)";
    let new_row = columns_sql("NEW.");
    let all_rows = columns_sql("artifact_documents.");
    tx.execute_batch(&format!(
        "DROP TRIGGER IF EXISTS search_artifacts_ai;
         DROP TRIGGER IF EXISTS search_artifacts_au;
         CREATE TRIGGER search_artifacts_ai AFTER INSERT ON artifact_documents BEGIN
             {insert} SELECT {new_row};
         END;
         CREATE TRIGGER search_artifacts_au AFTER UPDATE ON artifact_documents BEGIN
             DELETE FROM search_artifacts_fts WHERE rowid = OLD.rowid;
             {insert} SELECT {new_row};
         END;
         DELETE FROM search_artifacts_fts;
         {insert} SELECT {all_rows} FROM artifact_documents;"
    ))
}
