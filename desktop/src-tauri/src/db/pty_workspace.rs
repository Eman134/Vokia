use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::connection::Db;
use super::error::DbError;
use super::settings::{SETTING_TERMINALS_KEPT_AWAKE, SETTING_TERMINAL_HIBERNATION};

pub const LAYOUT_AUTO: &str = "auto";
pub const LAYOUT_COLUMNS: &str = "columns";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedPtySession {
    pub id: String,
    pub position: i64,
    pub provider_id: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    pub cwd: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub live_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cli_session_id: Option<String>,
    pub cols: u16,
    pub rows: u16,
    pub created_at: u64,
    pub updated_at: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedPtyWorkspaceState {
    pub workspace_open: bool,
    pub dock_mode: bool,
    pub layout_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focused_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zoomed_id: Option<String>,
}

impl Default for PersistedPtyWorkspaceState {
    fn default() -> Self {
        Self {
            workspace_open: false,
            dock_mode: false,
            layout_mode: LAYOUT_AUTO.to_string(),
            focused_id: None,
            zoomed_id: None,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PersistedPtyWorkspace {
    pub state: PersistedPtyWorkspaceState,
    pub sessions: Vec<PersistedPtySession>,
}

fn normalize_layout_mode(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case(LAYOUT_COLUMNS) {
        LAYOUT_COLUMNS.to_string()
    } else {
        LAYOUT_AUTO.to_string()
    }
}

fn normalize_optional(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
}

impl Db {
    // Minutos parado até o terminal hibernar; None = desligado.
    pub fn terminal_hibernation_minutes(&self) -> Result<Option<u64>, DbError> {
        Ok(self
            .load_settings()?
            .get(SETTING_TERMINAL_HIBERNATION)
            .and_then(|value| value.parse().ok()))
    }

    pub fn terminals_kept_awake(&self) -> Result<Vec<String>, DbError> {
        Ok(self
            .load_settings()?
            .get(SETTING_TERMINALS_KEPT_AWAKE)
            .and_then(|raw| serde_json::from_str(raw).ok())
            .unwrap_or_default())
    }

    pub fn set_terminal_keep_awake(&self, id: &str, keep_awake: bool) -> Result<(), DbError> {
        let mut kept = self.terminals_kept_awake()?;
        if kept.iter().any(|known| known == id) == keep_awake {
            return Ok(());
        }
        if keep_awake {
            kept.push(id.to_string());
        } else {
            kept.retain(|known| known != id);
        }
        self.save_setting(SETTING_TERMINALS_KEPT_AWAKE, &serde_json::json!(kept).to_string())
    }

    pub fn load_pty_workspace(&self) -> Result<PersistedPtyWorkspace, DbError> {
        let conn = self.read_conn()?;
        let state = conn
            .query_row(
                "SELECT workspace_open, dock_mode, layout_mode, focused_id, zoomed_id \
                 FROM pty_workspace_state WHERE id = 1",
                [],
                |row| {
                    let layout_raw: String = row.get(2)?;
                    Ok(PersistedPtyWorkspaceState {
                        workspace_open: row.get::<_, i64>(0)? != 0,
                        dock_mode: row.get::<_, i64>(1)? != 0,
                        layout_mode: normalize_layout_mode(&layout_raw),
                        focused_id: row.get(3)?,
                        zoomed_id: row.get(4)?,
                    })
                },
            )
            .optional()?
            .unwrap_or_default();

        let mut stmt = conn.prepare_cached(
            "SELECT id, position, provider_id, model, effort, cwd, title, live_title, \
                    cli_session_id, cols, rows, created_at, updated_at \
             FROM pty_workspace_sessions \
             ORDER BY position ASC, created_at ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(PersistedPtySession {
                id: row.get(0)?,
                position: row.get(1)?,
                provider_id: row.get(2)?,
                model: row.get(3)?,
                effort: row.get(4)?,
                cwd: row.get(5)?,
                title: row.get(6)?,
                live_title: row.get(7)?,
                cli_session_id: row.get(8)?,
                cols: row.get::<_, i64>(9)?.clamp(20, 400) as u16,
                rows: row.get::<_, i64>(10)?.clamp(5, 200) as u16,
                created_at: row.get::<_, i64>(11)?.max(0) as u64,
                updated_at: row.get::<_, i64>(12)?.max(0) as u64,
            })
        })?;
        let sessions = rows.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(PersistedPtyWorkspace { state, sessions })
    }

    pub fn upsert_pty_session(&self, session: &PersistedPtySession) -> Result<(), DbError> {
        let conn = self.conn()?;
        let position = if session.position >= 0 {
            session.position
        } else {
            let existing: Option<i64> = conn
                .query_row(
                    "SELECT position FROM pty_workspace_sessions WHERE id = ?1",
                    [&session.id],
                    |row| row.get(0),
                )
                .optional()?;
            match existing {
                Some(pos) => pos,
                None => conn.query_row(
                    "SELECT COALESCE(MAX(position) + 1, 0) FROM pty_workspace_sessions",
                    [],
                    |row| row.get(0),
                )?,
            }
        };

        conn.execute(
            "INSERT INTO pty_workspace_sessions \
             (id, position, provider_id, model, effort, cwd, title, live_title, cli_session_id, cols, rows, created_at, updated_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) \
             ON CONFLICT(id) DO UPDATE SET \
                position = excluded.position, \
                provider_id = excluded.provider_id, \
                model = excluded.model, \
                effort = excluded.effort, \
                cwd = excluded.cwd, \
                title = excluded.title, \
                live_title = COALESCE(excluded.live_title, pty_workspace_sessions.live_title), \
                cli_session_id = COALESCE(excluded.cli_session_id, pty_workspace_sessions.cli_session_id), \
                cols = excluded.cols, \
                rows = excluded.rows, \
                updated_at = excluded.updated_at",
            params![
                session.id,
                position,
                session.provider_id,
                session.model,
                normalize_optional(session.effort.as_deref()),
                session.cwd,
                session.title,
                normalize_optional(session.live_title.as_deref()),
                normalize_optional(session.cli_session_id.as_deref()),
                i64::from(session.cols),
                i64::from(session.rows),
                session.created_at as i64,
                session.updated_at as i64,
            ],
        )?;
        Ok(())
    }

    pub fn update_pty_cli_session_id(
        &self,
        id: &str,
        cli_session_id: Option<&str>,
        updated_at: u64,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE pty_workspace_sessions SET cli_session_id = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, normalize_optional(cli_session_id), updated_at as i64],
        )?;
        Ok(())
    }

    pub fn update_pty_live_title(
        &self,
        id: &str,
        live_title: Option<&str>,
        updated_at: u64,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE pty_workspace_sessions SET live_title = ?2, updated_at = ?3 WHERE id = ?1",
            params![id, normalize_optional(live_title), updated_at as i64],
        )?;
        Ok(())
    }

    pub fn update_pty_dimensions(
        &self,
        id: &str,
        cols: u16,
        rows: u16,
        updated_at: u64,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE pty_workspace_sessions SET cols = ?2, rows = ?3, updated_at = ?4 WHERE id = ?1",
            params![id, i64::from(cols), i64::from(rows), updated_at as i64],
        )?;
        Ok(())
    }

    pub fn reorder_pty_sessions(
        &self,
        ordered_ids: &[String],
        updated_at: u64,
    ) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let existing_ids: Vec<String> = {
            let mut stmt = tx.prepare_cached(
                "SELECT id FROM pty_workspace_sessions ORDER BY position ASC, created_at ASC",
            )?;
            let rows = stmt.query_map([], |row| row.get(0))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()?
        };
        let mut final_order: Vec<&str> = Vec::with_capacity(existing_ids.len());
        for id in ordered_ids {
            if existing_ids.iter().any(|known| known == id)
                && !final_order.iter().any(|added| *added == id.as_str())
            {
                final_order.push(id.as_str());
            }
        }
        for id in &existing_ids {
            if !final_order.iter().any(|added| *added == id.as_str()) {
                final_order.push(id.as_str());
            }
        }
        for (position, id) in final_order.iter().enumerate() {
            tx.execute(
                "UPDATE pty_workspace_sessions SET position = ?1, updated_at = ?2 WHERE id = ?3",
                params![position as i64, updated_at as i64, id],
            )?;
        }
        tx.commit()?;
        Ok(())
    }

    pub fn delete_pty_session(&self, id: &str) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        tx.execute("DELETE FROM pty_workspace_sessions WHERE id = ?1", [id])?;
        let remaining: i64 = tx.query_row(
            "SELECT COUNT(*) FROM pty_workspace_sessions",
            [],
            |row| row.get(0),
        )?;
        tx.execute(
            "UPDATE pty_workspace_state SET \
                focused_id = CASE WHEN focused_id = ?1 THEN NULL ELSE focused_id END, \
                zoomed_id = CASE WHEN zoomed_id = ?1 THEN NULL ELSE zoomed_id END, \
                workspace_open = CASE WHEN ?2 = 0 THEN 0 ELSE workspace_open END \
             WHERE id = 1",
            params![id, remaining],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn save_pty_workspace_state(
        &self,
        state: &PersistedPtyWorkspaceState,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO pty_workspace_state \
             (id, workspace_open, dock_mode, layout_mode, focused_id, zoomed_id) \
             VALUES (1, ?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(id) DO UPDATE SET \
                workspace_open = excluded.workspace_open, \
                dock_mode = excluded.dock_mode, \
                layout_mode = excluded.layout_mode, \
                focused_id = excluded.focused_id, \
                zoomed_id = excluded.zoomed_id",
            params![
                i64::from(state.workspace_open),
                i64::from(state.dock_mode),
                normalize_layout_mode(&state.layout_mode),
                normalize_optional(state.focused_id.as_deref()),
                normalize_optional(state.zoomed_id.as_deref()),
            ],
        )?;
        Ok(())
    }

    pub fn sync_pty_sessions(&self, sessions: &[PersistedPtySession]) -> Result<(), DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        for (idx, session) in sessions.iter().enumerate() {
            let pos = if session.position >= 0 {
                session.position
            } else {
                idx as i64
            };
            tx.execute(
                "INSERT INTO pty_workspace_sessions \
                 (id, position, provider_id, model, effort, cwd, title, live_title, cli_session_id, cols, rows, created_at, updated_at) \
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13) \
                 ON CONFLICT(id) DO UPDATE SET \
                    position = excluded.position, \
                    provider_id = excluded.provider_id, \
                    model = excluded.model, \
                    effort = excluded.effort, \
                    cwd = excluded.cwd, \
                    title = excluded.title, \
                    live_title = COALESCE(excluded.live_title, pty_workspace_sessions.live_title), \
                    cli_session_id = COALESCE(excluded.cli_session_id, pty_workspace_sessions.cli_session_id), \
                    cols = excluded.cols, \
                    rows = excluded.rows, \
                    updated_at = excluded.updated_at",
                params![
                    session.id,
                    pos,
                    session.provider_id,
                    session.model,
                    normalize_optional(session.effort.as_deref()),
                    session.cwd,
                    session.title,
                    normalize_optional(session.live_title.as_deref()),
                    normalize_optional(session.cli_session_id.as_deref()),
                    i64::from(session.cols),
                    i64::from(session.rows),
                    session.created_at as i64,
                    session.updated_at as i64,
                ],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
}
