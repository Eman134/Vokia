use rusqlite::{params, Connection};

use super::error::DbError;
use super::messages::{ClearConversationScope, GENERAL_CHANNEL_ID};

const PLAN_ITEM_PREFIX: &str = "plano-";

// Decisões respondidas e resultados de permissão fazem parte da conversa: limpar uma tela apaga o que ela mostrava.
// Decisão ainda aberta fica, porque o agente continua esperando por ela.
pub(super) fn clear_answered_history(
    conn: &Connection,
    project_id: i64,
    scope: Option<&ClearConversationScope>,
) -> Result<(), DbError> {
    match scope.and_then(|s| s.kind.as_deref()).unwrap_or("all") {
        "agent" | "copy" => {
            if let Some(agent) = scope.and_then(|s| s.agent.as_deref()) {
                conn.execute(
                    "DELETE FROM decisions WHERE project_id = ?1 AND resolved_at IS NOT NULL \
                     AND item_id IS NULL AND channel_id IS NULL AND agent = ?2",
                    params![project_id, agent],
                )?;
                conn.execute(
                    "DELETE FROM permission_results WHERE project_id = ?1 AND agent = ?2",
                    params![project_id, agent],
                )?;
            }
        }
        "general" => clear_channel_decisions(conn, project_id, GENERAL_CHANNEL_ID)?,
        "channel" => {
            if let Some(channel_id) = scope.and_then(|s| s.channel_id) {
                clear_channel_decisions(conn, project_id, channel_id)?;
            }
        }
        "thread" => {
            if let Some(item_id) = scope.and_then(|s| s.item_id.as_deref()) {
                clear_item_decisions(conn, project_id, item_id)?;
            }
        }
        "triage" => {
            for item_id in scope.map(|s| s.item_ids.as_slice()).unwrap_or_default() {
                clear_item_decisions(conn, project_id, item_id)?;
            }
        }
        _ => {
            conn.execute(
                "DELETE FROM decisions WHERE project_id = ?1 AND resolved_at IS NOT NULL",
                [project_id],
            )?;
            conn.execute("DELETE FROM permission_results WHERE project_id = ?1", [project_id])?;
        }
    }
    Ok(())
}

fn clear_channel_decisions(conn: &Connection, project_id: i64, channel_id: i64) -> Result<(), DbError> {
    conn.execute(
        "DELETE FROM decisions WHERE project_id = ?1 AND resolved_at IS NOT NULL AND item_id IS NULL AND channel_id = ?2",
        params![project_id, channel_id],
    )?;
    Ok(())
}

// A thread mostra também as decisões dos itens do plano do card (`plano-<card>.<n>`).
fn clear_item_decisions(conn: &Connection, project_id: i64, item_id: &str) -> Result<(), DbError> {
    let plan_prefix = format!("{PLAN_ITEM_PREFIX}{item_id}.");
    conn.execute(
        "DELETE FROM decisions WHERE project_id = ?1 AND resolved_at IS NOT NULL \
         AND (item_id = ?2 OR substr(item_id, 1, length(?3)) = ?3)",
        params![project_id, item_id, plan_prefix],
    )?;
    Ok(())
}
