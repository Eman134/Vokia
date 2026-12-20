use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::DbState;

use super::history::{UNDO_WRITER, USER_WRITER};

const EXCHANGE_MAX_CHARS: usize = 6000;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrototypeTurnsArgs {
    pub project_id: i64,
    pub id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrototypeTurn {
    pub version_id: i64,
    pub prompt: Option<String>,
    pub response: Option<String>,
}

fn clipped(text: String) -> String {
    text.chars().take(EXCHANGE_MAX_CHARS).collect()
}

// Um item por versão guardada antes do turno de um agente; edições do usuário e desfazer não têm conversa.
pub(crate) fn prototype_turns_exec(app: &AppHandle, args: PrototypeTurnsArgs) -> Result<Vec<PrototypeTurn>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let versions = db.list_artifact_versions(args.project_id, &args.id).map_err(|error| error.to_string())?;
    let mut turns = Vec::new();
    for version in versions {
        let Some(agent) = version.author.as_deref().filter(|author| ![USER_WRITER, UNDO_WRITER].contains(author)) else {
            continue;
        };
        let exchange = db
            .turn_exchange(args.project_id, agent, version.created_at)
            .map_err(|error| error.to_string())?;
        turns.push(PrototypeTurn {
            version_id: version.id,
            prompt: exchange.prompt.map(clipped),
            response: exchange.response.map(clipped),
        });
    }
    Ok(turns)
}
