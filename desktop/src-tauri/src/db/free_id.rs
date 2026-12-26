use rusqlite::{params, Connection};

use super::error::DbError;

// Primeiro id livre num projeto: `base`, depois `base-2`, `base-3`... `exists_sql` recebe o projeto (?1) e o candidato (?2).
pub(super) struct FreeId {
    exists_sql: &'static str,
    separator: &'static str,
    max_chars: Option<usize>,
}

impl FreeId {
    pub(super) const fn hyphenated(exists_sql: &'static str) -> Self {
        Self { exists_sql, separator: "-", max_chars: None }
    }

    pub(super) const fn joined(exists_sql: &'static str) -> Self {
        Self { exists_sql, separator: "", max_chars: None }
    }

    pub(super) const fn capped(self, max_chars: usize) -> Self {
        Self { max_chars: Some(max_chars), ..self }
    }

    pub(super) fn next(&self, conn: &Connection, project_id: i64, base: &str) -> Result<String, DbError> {
        let mut candidate = base.to_string();
        let mut number = 2;
        while conn.query_row(self.exists_sql, params![project_id, candidate], |row| row.get(0))? {
            candidate = self.numbered(base, number);
            number += 1;
        }
        Ok(candidate)
    }

    fn numbered(&self, base: &str, number: u32) -> String {
        let suffix = format!("{}{number}", self.separator);
        match self.max_chars {
            Some(max) => base.chars().take(max.saturating_sub(suffix.len())).chain(suffix.chars()).collect(),
            None => format!("{base}{suffix}"),
        }
    }
}
