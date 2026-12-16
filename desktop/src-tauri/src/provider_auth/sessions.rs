use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::io::{AsyncBufReadExt, AsyncRead, BufReader};
use tokio::process::ChildStdin;
use tokio::sync::Mutex as AsyncMutex;

use super::model::ProviderLoginState;
use super::output::{extract_device_code, extract_first_url};
use crate::provider_env::redact_registered_secrets;

const COLLECTED_OUTPUT_MAX_BYTES: usize = 8192;

pub(super) struct ActiveLoginSession {
    pub(super) state: ProviderLoginState,
    pub(super) pid: Option<u32>,
    pub(super) stdin: Option<Arc<AsyncMutex<ChildStdin>>>,
}

#[derive(Clone, Default)]
pub(super) struct LoginSessions(Arc<Mutex<HashMap<String, ActiveLoginSession>>>);

impl LoginSessions {
    pub(super) fn with<T>(
        &self,
        job: impl FnOnce(&mut HashMap<String, ActiveLoginSession>) -> T,
    ) -> T {
        let mut guard = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        job(&mut guard)
    }

    pub(super) fn state_of(&self, provider_id: &str) -> Option<ProviderLoginState> {
        self.with(|sessions| sessions.get(provider_id).map(|s| s.state.clone()))
    }

    pub(super) fn set(
        &self,
        provider_id: &str,
        state: ProviderLoginState,
        pid: Option<u32>,
        stdin: Option<Arc<AsyncMutex<ChildStdin>>>,
    ) {
        self.with(|sessions| {
            sessions.insert(
                provider_id.to_string(),
                ActiveLoginSession { state, pid, stdin },
            )
        });
    }

    // A CLI imprime o link e o código de dispositivo em linhas soltas; o primeiro de cada um vale.
    fn record_output(&self, provider_id: &str, line: &str) {
        let url = extract_first_url(line);
        let user_code = extract_device_code(line);
        if url.is_none() && user_code.is_none() {
            return;
        }
        self.with(|sessions| {
            let Some(session) = sessions.get_mut(provider_id) else {
                return;
            };
            if session.state.url.is_none() {
                session.state.url = url;
            }
            if session.state.user_code.is_none() {
                session.state.user_code = user_code;
            }
        });
    }

    // Lê o fluxo linha a linha, sem segredos, acumulando uma amostra limitada para classificar erros.
    pub(super) async fn pump_lines<R: AsyncRead + Unpin>(
        self,
        stream: R,
        provider_id: String,
        collected: Arc<AsyncMutex<String>>,
    ) {
        let mut lines = BufReader::new(stream).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let clean = redact_registered_secrets(&line);
            {
                let mut buf = collected.lock().await;
                if buf.len() < COLLECTED_OUTPUT_MAX_BYTES {
                    buf.push_str(&clean);
                    buf.push('\n');
                }
            }
            self.record_output(&provider_id, &clean);
        }
    }
}
