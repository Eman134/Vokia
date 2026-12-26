use tauri::AppHandle;

use super::super::adapters::isolation::isolated_config;
use super::super::error::FlowError;
use super::ask::{ask_candidates, text_candidates};
use super::model::ResolvedCandidate;
use crate::agents::{Agent, AgentProfile};
use crate::claude::{Access, Reply};
use crate::i18n;
use crate::state::AppState;

const NO_PROJECT: i64 = 0;

pub(crate) struct IsolatedAsk<'a> {
    pub app: &'a AppHandle,
    pub state: &'a AppState,
    pub agent: &'a Agent,
    pub profile: &'a AgentProfile,
}

pub(crate) struct Isolation {
    pub available: bool,
    // Quem responderia sem a garantia, para o aviso ao usuário.
    pub open_provider: Option<String>,
}

fn lock(mut candidate: ResolvedCandidate) -> Result<ResolvedCandidate, ResolvedCandidate> {
    match isolated_config(&candidate.provider, &candidate.model) {
        Some(config) => {
            candidate.provider = config;
            Ok(candidate)
        }
        None => Err(candidate),
    }
}

impl IsolatedAsk<'_> {
    // Separa quem roda sem ferramentas de quem não dá essa garantia, na ordem de preferência de cada grupo.
    fn candidates(&self) -> Result<(Vec<ResolvedCandidate>, Vec<ResolvedCandidate>), FlowError> {
        let (mut locked, mut open) = (Vec::new(), Vec::new());
        for candidate in text_candidates(self.app, self.state, self.agent, self.profile)? {
            match lock(candidate) {
                Ok(candidate) => locked.push(candidate),
                Err(candidate) => open.push(candidate),
            }
        }
        Ok((locked, open))
    }

    pub(crate) fn isolation(&self) -> Result<Isolation, FlowError> {
        let (locked, open) = self.candidates()?;
        Ok(Isolation {
            available: !locked.is_empty(),
            open_provider: open.first().map(|candidate| candidate.provider.label.clone()),
        })
    }

    // Para conteúdo de terceiros, que pode trazer instruções escondidas para o modelo.
    pub(crate) async fn ask(&self, message: &str, role: &str, allow_open: bool) -> Result<Reply, FlowError> {
        let (mut candidates, open) = self.candidates()?;
        if allow_open {
            candidates.extend(open);
        }
        let mut last_error = None;
        // Um de cada vez: a CLI que falhar ou furar a trava passa a vez para a próxima, qualquer que seja o erro.
        for candidate in candidates {
            let turn = ask_candidates(
                self.app,
                self.state,
                self.agent,
                self.profile,
                vec![candidate],
                message,
                role,
                Access::Isolated,
                NO_PROJECT,
            );
            match turn.await {
                Ok(reply) => return Ok(reply),
                Err(error) => last_error = Some(error),
            }
        }
        Err(last_error.unwrap_or_else(|| {
            let locale = i18n::locale_from_app(self.app);
            FlowError::CliUnavailable(i18n::text(locale, "orchestrator.noIsolatedProvider").to_string())
        }))
    }
}
