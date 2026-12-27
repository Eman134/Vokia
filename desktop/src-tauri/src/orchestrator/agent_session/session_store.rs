use std::path::PathBuf;

use tauri::{AppHandle, Manager};

use crate::claude::ProjectAccess;
use crate::db::{
    Db, DbError, DbState,
};
use crate::events::VokiaEvent;
use crate::permissions::ExecutionMode;
use crate::session_key::SessionKey;

use super::call::AgentCall;
use super::super::emit::emit;
use super::super::error::FlowError;

pub(in crate::orchestrator) struct SessionStore<'a> {
    pub(super) app: &'a AppHandle,
    pub(super) key: SessionKey,
}

impl SessionStore<'_> {
    pub(in crate::orchestrator) fn load(&self) -> Result<Option<String>, FlowError> {
        let state = self.app.state::<DbState>();
        let Some(db) = state.db() else {
            return Ok(None);
        };
        db.agent_session(&self.key).map_err(FlowError::SessionStore)
    }

    pub(in crate::orchestrator) fn save(&self, session_id: &str) -> Result<(), FlowError> {
        self.write(|db| db.save_agent_session(&self.key, session_id))
    }

    pub(in crate::orchestrator) fn stash(&self, item_id: &str, session_id: &str) -> Result<(), FlowError> {
        self.write(|db| db.stash_card_session(&self.key, item_id, session_id))
    }

    pub(in crate::orchestrator) fn take_stashed(&self, item_id: &str) -> Result<Option<String>, FlowError> {
        let state = self.app.state::<DbState>();
        let Some(db) = state.db() else {
            return Ok(None);
        };
        db.take_card_session(&self.key, item_id).map_err(FlowError::SessionStore)
    }

    pub(in crate::orchestrator) fn clear(&self) -> Result<(), FlowError> {
        self.write(|db| db.clear_agent_session(&self.key))
    }

    // Falha ao gravar não derruba a resposta: a sessão segue viva e o usuário é avisado.
    pub(super) fn write(&self, action: impl FnOnce(&Db) -> Result<(), DbError>) -> Result<(), FlowError> {
        let state = self.app.state::<DbState>();
        let Some(db) = state.db() else {
            return Ok(());
        };
        match action(db) {
            Ok(()) => Ok(()),
            Err(error) => emit(
                self.app,
                VokiaEvent::Error {
                    message: FlowError::SessionStore(error).to_string(),
                },
            ),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Attempt {
    Reuse,
    Open,
    Resume,
    Minimal,
}

#[derive(Clone, PartialEq, Eq)]
pub(in crate::orchestrator) struct Place {
    pub(super) dir: PathBuf,
    pub(super) item_id: Option<String>,
    // As ferramentas entram na abertura do processo: mudar de modo exige reabrir a sessão.
    pub(super) mode: ExecutionMode,
}

impl Place {
    pub(super) fn of(project: ProjectAccess<'_>, call: &AgentCall) -> Self {
        Self {
            dir: project.dir.to_path_buf(),
            item_id: call.item_id.clone(),
            mode: project.mode.session_mode(),
        }
    }

    pub(in crate::orchestrator) fn for_preload(dir: PathBuf, mode: ExecutionMode) -> Self {
        Self { dir, item_id: None, mode: mode.session_mode() }
    }
}
