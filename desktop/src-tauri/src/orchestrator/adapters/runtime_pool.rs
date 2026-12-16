use std::path::Path;
use std::time::Instant;

use super::{acp, codex_app_server};
use crate::agents::Agent;
use crate::claude::ClaudeError;
use crate::orchestrator::error::FlowError;
use crate::providers::{ProviderConfig, ProviderProtocol};
use crate::session_key::SessionKey;
use crate::usage::model::ProviderPlanUsage;

/// Pool genérico de runtimes persistentes dos adaptadores de provedores.
/// Mantém detalhes específicos de cada protocolo encapsulados atrás da camada de adaptadores.
#[derive(Default)]
pub(crate) struct AdapterRuntimePool {
    pub(super) codex: codex_app_server::CodexIdleSessions,
    pub(super) acp: acp::AcpRuntimePool,
}

impl AdapterRuntimePool {
    pub(crate) async fn reap_idle(&self, is_externally_busy: impl Fn(&SessionKey) -> bool) {
        let _ = self
            .codex
            .reap_idle(Instant::now(), &is_externally_busy)
            .await;
        let _ = self.acp.reap_idle(Instant::now(), is_externally_busy).await;
    }

    pub(crate) async fn archive_project(&self, project_id: i64) {
        let _ = self.codex.archive_project(project_id).await;
        self.acp.archive_project(project_id).await;
    }

    pub(crate) async fn archive_agent(&self, agent: &Agent) {
        let _ = self.codex.archive_agent(agent).await;
        self.acp.archive_agent(agent).await;
    }

    pub(crate) async fn archive_worktree(
        &self,
        project_id: i64,
        item_id: &str,
        worktree_path: Option<&Path>,
    ) {
        let _ = self
            .codex
            .archive_worktree(project_id, item_id, worktree_path)
            .await;
        self.acp
            .archive_worktree(project_id, item_id, worktree_path)
            .await;
    }

    pub(crate) async fn archive_all(&self) {
        let _ = self.codex.archive_all().await;
        self.acp.archive_all().await;
    }

    pub(crate) fn shutdown_all(&self) {
        self.codex.shutdown_all_sync();
        self.acp.shutdown_all_sync();
    }

    pub(crate) async fn steer_turn(
        &self,
        key: &SessionKey,
        message: &str,
    ) -> Result<bool, FlowError> {
        if self
            .codex
            .steer_turn(key, message)
            .await
            .map_err(FlowError::Claude)?
        {
            return Ok(true);
        }
        self.acp
            .steer_turn(key, message)
            .await
            .map_err(FlowError::Claude)
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) async fn interrupt_turn(&self, key: &SessionKey) -> Result<bool, FlowError> {
        if self
            .codex
            .interrupt_turn(key)
            .await
            .map_err(FlowError::Claude)?
        {
            return Ok(true);
        }
        self.acp
            .interrupt_turn(key)
            .await
            .map_err(FlowError::Claude)
    }

    #[allow(dead_code)]
    pub(crate) fn acp_session_status(&self, key: &SessionKey) -> acp::AcpSessionStatus {
        self.acp.session_status(key)
    }

    #[allow(dead_code)]
    pub(crate) async fn restart_acp_session(&self, key: &SessionKey) -> bool {
        self.acp.restart_session(key).await
    }

    #[allow(dead_code)]
    pub(crate) async fn discover_models(
        &self,
        protocol: ProviderProtocol,
        program: &Path,
        user_args: &[String],
    ) -> Result<Option<Vec<String>>, String> {
        self.discover_models_for_provider(protocol, program, user_args, None)
            .await
    }

    pub(crate) async fn discover_models_for_provider(
        &self,
        protocol: ProviderProtocol,
        program: &Path,
        user_args: &[String],
        provider: Option<&ProviderConfig>,
    ) -> Result<Option<Vec<String>>, String> {
        match protocol {
            ProviderProtocol::CodexAppServer => self
                .codex
                .list_models(program, user_args)
                .await
                .map(Some)
                .map_err(|err| err.to_string()),
            ProviderProtocol::Acp => self
                .acp
                .discover_models(program, user_args, provider)
                .await
                .map(Some)
                .map_err(|err| err.to_string()),
            _ => Ok(None),
        }
    }

    pub(crate) async fn read_rate_limits(
        &self,
        protocol: ProviderProtocol,
        program: &Path,
        user_args: &[String],
        now_ms: u64,
    ) -> Result<Option<ProviderPlanUsage>, String> {
        match protocol {
            ProviderProtocol::CodexAppServer => self
                .codex
                .read_rate_limits(program, user_args, now_ms)
                .await
                .map_err(|err| err.to_string()),
            _ => Ok(None),
        }
    }
}

pub(crate) async fn test_persistent_provider(
    config: &ProviderConfig,
    program: &Path,
    user_args: &[String],
    model: &str,
    limit: std::time::Duration,
) -> Option<Result<String, ClaudeError>> {
    match config.protocol {
        ProviderProtocol::CodexAppServer => {
            Some(codex_app_server::test_connection(program, user_args, model, config, limit).await)
        }
        ProviderProtocol::Acp => {
            let pool = acp::AcpRuntimePool::default();
            Some(
                pool.test_connection(program, user_args, model, config, limit)
                    .await,
            )
        }
        _ => None,
    }
}
