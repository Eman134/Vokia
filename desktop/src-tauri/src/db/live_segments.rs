use rusqlite::params;

use crate::claude::TurnActivity;
use crate::events::Speaker;

use super::connection::Db;
use super::ephemeral_runs::{progress_from, EphemeralProgress};
use super::error::DbError;
use super::message_insert::{insert_message_row, MessageRow};
use super::messages::anchored_channel;

// Conversa em que o agente escreve: card ou canal; sem origem, o #geral.
#[derive(Clone)]
pub struct SegmentPlace {
    pub project_id: i64,
    pub agent: String,
    pub item_id: Option<String>,
    pub channel_id: Option<i64>,
}

pub struct LiveSegment {
    pub id: i64,
    pub place: SegmentPlace,
    pub progress: EphemeralProgress,
    pub updated_at: i64,
}

impl Db {
    // Sem `id` é a primeira gravação do turno; devolve o da linha, para as seguintes.
    pub fn save_live_segment(
        &self,
        id: Option<i64>,
        place: &SegmentPlace,
        progress: &EphemeralProgress,
    ) -> Result<i64, DbError> {
        let activity = serde_json::to_string(&progress.activity).ok();
        let conn = self.conn()?;
        Ok(conn.query_row(
            "INSERT INTO live_segments(id, project_id, agent, item_id, channel_id, partial_text, partial_activity, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, CAST(unixepoch('subsec') * 1000 AS INTEGER))
             ON CONFLICT(id) DO UPDATE SET partial_text = excluded.partial_text,
                partial_activity = excluded.partial_activity, updated_at = excluded.updated_at
             RETURNING id",
            params![id, place.project_id, place.agent, place.item_id, place.channel_id, progress.text, activity],
            |row| row.get(0),
        )?)
    }

    pub fn delete_live_segment(&self, id: i64) -> Result<(), DbError> {
        self.conn()?.execute("DELETE FROM live_segments WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn live_segments(&self) -> Result<Vec<LiveSegment>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(
            "SELECT id, project_id, agent, item_id, channel_id, partial_text, partial_activity, updated_at
             FROM live_segments ORDER BY updated_at, id",
        )?;
        let rows = statement.query_map([], |row| {
            Ok(LiveSegment {
                id: row.get(0)?,
                place: SegmentPlace {
                    project_id: row.get(1)?,
                    agent: row.get(2)?,
                    item_id: row.get(3)?,
                    channel_id: row.get(4)?,
                },
                progress: progress_from(row.get(5)?, row.get(6)?),
                updated_at: row.get(7)?,
            })
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    // Na mesma transação: fechar o app no meio não pode repetir a mensagem na próxima abertura.
    // A hora é a da última gravação, para a Retomada contar o trecho como parte do pedido cortado.
    pub fn post_live_segment(
        &self,
        segment: &LiveSegment,
        text: &str,
        activity: Option<&TurnActivity>,
    ) -> Result<(), DbError> {
        let activity = activity
            .map(serde_json::to_string)
            .transpose()
            .map_err(|error| DbError::MessageActivityData(error.to_string()))?;
        let place = &segment.place;
        let mut conn = self.conn()?;
        let tx = conn.transaction()?;
        insert_message_row(
            &tx,
            MessageRow {
                project_id: place.project_id,
                from: &place.agent,
                to: Speaker::User.as_str(),
                text,
                time: segment.updated_at,
                channel_id: anchored_channel(place.channel_id, place.item_id.as_deref()),
                item_id: place.item_id.as_deref(),
                activity,
                request_proposal: None,
                usage: None,
            },
        )?;
        tx.execute("DELETE FROM live_segments WHERE id = ?1", [segment.id])?;
        tx.commit()?;
        Ok(())
    }
}
