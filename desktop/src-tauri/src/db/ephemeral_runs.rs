use rusqlite::{params, OptionalExtension, Row};
use serde::{Deserialize, Serialize};

use crate::claude::TurnActivity;
use crate::permissions::ExecutionMode;

use super::connection::Db;
use super::ephemeral::{insert_message, EphemeralMessage};
use super::error::DbError;

pub const EPHEMERAL_RUN_RUNNING: &str = "em_andamento";
pub const EPHEMERAL_RUN_INTERRUPTED: &str = "interrompido";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InFlightEphemeralTurn {
    pub room_id: String,
    pub text: String,
    pub cwd_override: Option<String>,
    pub execution_mode: Option<ExecutionMode>,
    #[serde(default)]
    pub agent_id: Option<String>,
    #[serde(default)]
    pub agent_name: Option<String>,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub started_at: i64,
}

// O que o agente já escreveu e fez no turno em andamento.
#[derive(Clone, Debug, Default)]
pub struct EphemeralProgress {
    pub text: String,
    pub activity: TurnActivity,
}

pub(super) fn progress_from(text: Option<String>, activity: Option<String>) -> EphemeralProgress {
    EphemeralProgress {
        text: text.unwrap_or_default(),
        activity: activity.and_then(|raw| serde_json::from_str(&raw).ok()).unwrap_or_default(),
    }
}

fn encode_mode(mode: Option<ExecutionMode>) -> Option<String> {
    mode.and_then(|value| serde_json::to_value(value).ok())
        .and_then(|value| value.as_str().map(ToOwned::to_owned))
}

fn decode_mode(raw: Option<String>) -> Option<ExecutionMode> {
    raw.and_then(|value| serde_json::from_value(serde_json::Value::String(value)).ok())
}

fn run_from_row(row: &Row<'_>) -> rusqlite::Result<InFlightEphemeralTurn> {
    let mode_raw: Option<String> = row.get(3)?;
    Ok(InFlightEphemeralTurn {
        room_id: row.get(0)?,
        text: row.get(1)?,
        cwd_override: row.get(2)?,
        execution_mode: decode_mode(mode_raw),
        agent_id: row.get(4)?,
        agent_name: row.get(5)?,
        provider_id: row.get(6)?,
        model: row.get(7)?,
        started_at: row.get(8)?,
    })
}

impl Db {
    pub fn upsert_ephemeral_run(
        &self,
        turn: &InFlightEphemeralTurn,
        state: &str,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "INSERT INTO ephemeral_runs (
                room_id, text, cwd_override, execution_mode,
                agent_id, agent_name, provider_id, model, state, started_at, ended_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, NULL)
             ON CONFLICT(room_id) DO UPDATE SET
                text = excluded.text,
                cwd_override = excluded.cwd_override,
                execution_mode = excluded.execution_mode,
                agent_id = excluded.agent_id,
                agent_name = excluded.agent_name,
                provider_id = excluded.provider_id,
                model = excluded.model,
                state = excluded.state,
                started_at = excluded.started_at,
                ended_at = NULL,
                partial_text = NULL,
                partial_activity = NULL,
                partial_posted = 0",
            params![
                turn.room_id,
                turn.text,
                turn.cwd_override,
                encode_mode(turn.execution_mode),
                turn.agent_id,
                turn.agent_name,
                turn.provider_id,
                turn.model,
                state,
                turn.started_at,
            ],
        )?;
        Ok(())
    }

    pub fn delete_ephemeral_run(&self, room_id: &str) -> Result<bool, DbError> {
        let conn = self.conn()?;
        let deleted = conn.execute("DELETE FROM ephemeral_runs WHERE room_id = ?1", [room_id])?;
        Ok(deleted > 0)
    }

    // Outro agente (ou outro provedor) assume o turno: o progresso guardado passa a ser só o dele.
    pub fn begin_ephemeral_progress(
        &self,
        room_id: &str,
        agent_id: &str,
        agent_name: &str,
        provider_id: &str,
        model: &str,
    ) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE ephemeral_runs SET agent_id = ?2, agent_name = ?3, provider_id = ?4, model = ?5,
                    partial_text = NULL, partial_activity = NULL, partial_posted = 0
             WHERE room_id = ?1 AND state = ?6",
            params![room_id, agent_id, agent_name, provider_id, model, EPHEMERAL_RUN_RUNNING],
        )?;
        Ok(())
    }

    pub fn save_ephemeral_progress(&self, room_id: &str, progress: &EphemeralProgress) -> Result<(), DbError> {
        let activity = serde_json::to_string(&progress.activity).ok();
        let conn = self.conn()?;
        conn.execute(
            "UPDATE ephemeral_runs SET partial_text = ?2, partial_activity = ?3 WHERE room_id = ?1 AND state = ?4",
            params![room_id, progress.text, activity, EPHEMERAL_RUN_RUNNING],
        )?;
        Ok(())
    }

    // A resposta completa já está na thread; repetir o progresso dela numa interrupção seria duplicar.
    pub fn clear_ephemeral_progress(&self, room_id: &str) -> Result<(), DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE ephemeral_runs SET partial_text = NULL, partial_activity = NULL WHERE room_id = ?1",
            [room_id],
        )?;
        Ok(())
    }

    pub fn ephemeral_progress(&self, room_id: &str) -> Result<EphemeralProgress, DbError> {
        let conn = self.read_conn()?;
        let found = conn
            .query_row(
                "SELECT partial_text, partial_activity FROM ephemeral_runs WHERE room_id = ?1",
                [room_id],
                |row| Ok(progress_from(row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        Ok(found.unwrap_or_default())
    }

    // Devolve o autor junto; None quando o progresso já virou mensagem ou o turno não tem agente.
    pub fn unposted_ephemeral_progress(
        &self,
        room_id: &str,
    ) -> Result<Option<(String, EphemeralProgress)>, DbError> {
        let conn = self.read_conn()?;
        Ok(conn
            .query_row(
                "SELECT agent_id, partial_text, partial_activity FROM ephemeral_runs
                 WHERE room_id = ?1 AND partial_posted = 0 AND agent_id IS NOT NULL",
                [room_id],
                |row| Ok((row.get(0)?, progress_from(row.get(1)?, row.get(2)?))),
            )
            .optional()?)
    }

    // Na mesma transação: fechar o app no meio não pode repetir a mensagem na próxima abertura.
    pub fn post_ephemeral_progress(
        &self,
        room_id: &str,
        from_agent: &str,
        to_agent: &str,
        text: &str,
        activity: Option<&str>,
    ) -> Result<EphemeralMessage, DbError> {
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        let message = insert_message(&tx, room_id, from_agent, to_agent, text, activity, None)?;
        tx.execute("UPDATE ephemeral_runs SET partial_posted = 1 WHERE room_id = ?1", [room_id])?;
        tx.commit()?;
        Ok(message)
    }

    pub fn interrupt_ephemeral_run(&self, room_id: &str) -> Result<Option<InFlightEphemeralTurn>, DbError> {
        let conn = self.conn()?;
        conn.execute(
            "UPDATE ephemeral_runs SET state = ?2, ended_at = CAST(unixepoch('subsec') * 1000 AS INTEGER)
             WHERE room_id = ?1",
            params![room_id, EPHEMERAL_RUN_INTERRUPTED],
        )?;
        Ok(conn
            .query_row(
                "SELECT room_id, text, cwd_override, execution_mode,
                        agent_id, agent_name, provider_id, model, started_at
                 FROM ephemeral_runs WHERE room_id = ?1",
                [room_id],
                run_from_row,
            )
            .optional()?)
    }

    pub fn list_ephemeral_runs(&self, state: &str) -> Result<Vec<InFlightEphemeralTurn>, DbError> {
        let conn = self.read_conn()?;
        let mut stmt = conn.prepare_cached(
            "SELECT room_id, text, cwd_override, execution_mode,
                    agent_id, agent_name, provider_id, model, started_at
             FROM ephemeral_runs
             WHERE state = ?1
             ORDER BY started_at, room_id",
        )?;
        let rows = stmt.query_map([state], run_from_row)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    pub fn read_interrupted_ephemeral_run(
        &self,
        room_id: &str,
    ) -> Result<Option<InFlightEphemeralTurn>, DbError> {
        let conn = self.read_conn()?;
        Ok(conn
            .query_row(
                "SELECT room_id, text, cwd_override, execution_mode,
                        agent_id, agent_name, provider_id, model, started_at
                 FROM ephemeral_runs
                 WHERE room_id = ?1 AND state = ?2",
                params![room_id, EPHEMERAL_RUN_INTERRUPTED],
                run_from_row,
            )
            .optional()?)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn take_interrupted_ephemeral_run(
        &self,
        room_id: &str,
    ) -> Result<Option<InFlightEphemeralTurn>, DbError> {
        let conn = self.conn()?;
        let found = conn
            .query_row(
                "SELECT room_id, text, cwd_override, execution_mode,
                        agent_id, agent_name, provider_id, model, started_at
                 FROM ephemeral_runs
                 WHERE room_id = ?1 AND state = ?2",
                params![room_id, EPHEMERAL_RUN_INTERRUPTED],
                run_from_row,
            )
            .optional()?;
        if found.is_some() {
            conn.execute(
                "DELETE FROM ephemeral_runs WHERE room_id = ?1 AND state = ?2",
                params![room_id, EPHEMERAL_RUN_INTERRUPTED],
            )?;
        }
        Ok(found)
    }

    pub fn discard_interrupted_ephemeral_run(&self, room_id: &str) -> Result<bool, DbError> {
        let conn = self.conn()?;
        let deleted = conn.execute(
            "DELETE FROM ephemeral_runs WHERE room_id = ?1 AND state = ?2",
            params![room_id, EPHEMERAL_RUN_INTERRUPTED],
        )?;
        Ok(deleted > 0)
    }
}
