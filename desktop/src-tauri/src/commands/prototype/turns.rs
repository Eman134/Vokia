use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::DbState;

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

// Um item por versão gravada antes do turno de um agente que já terminou; edições do usuário e desfazer não têm conversa.
pub(crate) fn prototype_turns_exec(app: &AppHandle, args: PrototypeTurnsArgs) -> Result<Vec<PrototypeTurn>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let versions = db.list_artifact_versions(args.project_id, &args.id).map_err(|error| error.to_string())?;
    Ok(versions
        .into_iter()
        .filter(|version| version.has_turn())
        .map(|version| PrototypeTurn {
            version_id: version.id,
            prompt: version.turn_prompt,
            response: version.turn_response,
        })
        .collect())
}
