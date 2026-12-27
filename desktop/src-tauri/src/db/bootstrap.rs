use rusqlite::Connection;

const SCHEMA: &str = include_str!("bootstrap.sql");

// Versão do esquema criado por `bootstrap.sql`. Não há migrações: toda mudança de esquema
// edita o `bootstrap.sql` e incrementa esta constante, e quem tem um banco antigo o recria.
// Exceção: tirar uma coluna que tinha DEFAULT não muda a versão, porque o banco antigo continua servindo com ela sobrando.
const SCHEMA_VERSION: i64 = 1;

// Cria o esquema num banco novo; num banco já criado, só confere se a versão é a esperada.
pub(super) fn init_schema(conn: &mut Connection) -> rusqlite::Result<()> {
    let existing: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'schema_version')",
        [],
        |row| row.get(0),
    )?;
    if !existing {
        let tx = conn.transaction()?;
        tx.execute_batch(SCHEMA)?;
        tx.execute("INSERT INTO schema_version(version) VALUES (?1)", [SCHEMA_VERSION])?;
        return tx.commit();
    }
    let current: i64 = conn.query_row(
        "SELECT COALESCE(MAX(version), 0) FROM schema_version",
        [],
        |row| row.get(0),
    )?;
    if current != SCHEMA_VERSION {
        return Err(rusqlite::Error::InvalidParameterName(format!(
            "banco na versão {current}; a versão esperada é {SCHEMA_VERSION}. Apague o banco para recriá-lo"
        )));
    }
    Ok(())
}

// Roda a cada abertura do banco.
pub(in crate::db) fn recover_interrupted_runs(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE orch_runs SET state = 'interrompido' WHERE state = 'em_andamento'",
        [],
    )?;
    conn.execute(
        "UPDATE ephemeral_runs SET state = 'interrompido' WHERE state = 'em_andamento'",
        [],
    )?;
    Ok(())
}
