use serde_json::Value;
use tauri::{AppHandle, Manager};

use crate::db::{Db, DbState};

// A que projeto uma chamada pertence, para o agente vinculado a um projeto não alcançar outro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scope {
    Global,
    // Recebe `projectId`; se o agente o omitir, vale o projeto dele.
    Project,
    // Recebe só o id de um registro: o projeto é o do dono.
    OwnedById(Owner),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    QueuedRequest,
    InterruptedRun,
    LearningSuggestion,
}

impl Owner {
    // None quando o registro não existe: o próprio comando responde com o erro dele.
    pub(super) fn project_id(self, app: &AppHandle, id: Option<&Value>) -> Result<Option<i64>, String> {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        self.find(db, id).map_err(|error| error.to_string())
    }

    fn find(self, db: &Db, id: Option<&Value>) -> Result<Option<i64>, crate::db::DbError> {
        let number = id.and_then(Value::as_i64);
        match self {
            Self::QueuedRequest => number.map_or(Ok(None), |id| db.queued_request_project(id)),
            Self::InterruptedRun => number.map_or(Ok(None), |id| db.run_project(id)),
            Self::LearningSuggestion => id.and_then(Value::as_str).map_or(Ok(None), |id| {
                Ok(db.get_learning_suggestion(id)?.map(|suggestion| suggestion.project_id))
            }),
        }
    }
}
