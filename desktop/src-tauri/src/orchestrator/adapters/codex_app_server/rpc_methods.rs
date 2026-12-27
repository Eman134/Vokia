use std::sync::atomic::Ordering;
use std::time::Duration;

use serde_json::{json, Value as Json};

use crate::claude::{Access, ClaudeError};
use crate::providers::ProviderConfig;
use crate::usage::model::ProviderPlanUsage;
use crate::usage::readers::codex::parse_rate_limits_rpc_message;

use super::errors::{classify_app_server_error, is_no_active_turn_error};
use super::process::terminate_process_tree;
use super::rpc::CodexRpcClient;
use super::thread_params::{
    approval_policy_for, build_thread_resume_params, build_thread_start_params, extract_thread_id,
    sandbox_policy_for,
    extract_turn_id, parse_model_list_result, ThreadParams,
};

pub(super) const METHOD_INITIALIZE: &str = "initialize";
pub(super) const METHOD_INITIALIZED: &str = "initialized";
pub(super) const METHOD_THREAD_START: &str = "thread/start";
pub(super) const METHOD_THREAD_RESUME: &str = "thread/resume";
pub(super) const METHOD_THREAD_UNSUBSCRIBE: &str = "thread/unsubscribe";
pub(super) const METHOD_THREAD_ARCHIVE: &str = "thread/archive";
pub(super) const METHOD_TURN_START: &str = "turn/start";
pub(super) const METHOD_TURN_STEER: &str = "turn/steer";
pub(super) const METHOD_TURN_INTERRUPT: &str = "turn/interrupt";
pub(super) const METHOD_MODEL_LIST: &str = "model/list";
pub(super) const METHOD_RATE_LIMITS_READ: &str = "account/rateLimits/read";
pub(super) const METHOD_RATE_LIMITS_UPDATED: &str = "account/rateLimits/updated";
impl CodexRpcClient {
    pub async fn initialize(&self, handshake_timeout: Duration) -> Result<(), ClaudeError> {
        let params = json!({
            "clientInfo": {
                "name": "vokia",
                "version": env!("CARGO_PKG_VERSION"),
            },
            "capabilities": {
                "experimentalApi": true
            }
        });
        self.request(METHOD_INITIALIZE, params, handshake_timeout)
            .await
            .map_err(|err| classify_app_server_error(&err.to_string(), "", None))?;
        self.notify(METHOD_INITIALIZED, json!({}))
            .map_err(|err| ClaudeError::SessionClosed(err.to_string()))?;
        Ok(())
    }

    pub async fn thread_start(
        &self,
        params: &ThreadParams<'_>,
        rpc_timeout: Duration,
    ) -> Result<String, ClaudeError> {
        let body = build_thread_start_params(params);
        let result = self
            .request(METHOD_THREAD_START, body, rpc_timeout)
            .await
            .map_err(|err| {
                classify_app_server_error(&err.to_string(), params.model, params.provider)
            })?;
        extract_thread_id(&result).ok_or_else(|| {
            ClaudeError::Reported(
                "codex app-server respondeu thread/start sem threadId.".to_string(),
            )
        })
    }

    pub async fn thread_resume(
        &self,
        thread_id: &str,
        params: &ThreadParams<'_>,
        rpc_timeout: Duration,
    ) -> Result<String, ClaudeError> {
        let body = build_thread_resume_params(thread_id, params);
        let result = self
            .request(METHOD_THREAD_RESUME, body, rpc_timeout)
            .await
            .map_err(|err| {
                classify_app_server_error(&err.to_string(), params.model, params.provider)
            })?;
        Ok(extract_thread_id(&result).unwrap_or_else(|| thread_id.to_string()))
    }

    pub async fn thread_unsubscribe(
        &self,
        thread_id: &str,
        rpc_timeout: Duration,
    ) -> Result<(), ClaudeError> {
        self.request(
            METHOD_THREAD_UNSUBSCRIBE,
            json!({ "threadId": thread_id }),
            rpc_timeout,
        )
        .await
        .map(|_| ())
        .map_err(|err| ClaudeError::Reported(err.to_string()))
    }

    pub async fn thread_archive(
        &self,
        thread_id: &str,
        rpc_timeout: Duration,
    ) -> Result<(), ClaudeError> {
        self.request(
            METHOD_THREAD_ARCHIVE,
            json!({ "threadId": thread_id }),
            rpc_timeout,
        )
        .await
        .map(|_| ())
        .map_err(|err| ClaudeError::Reported(err.to_string()))
    }

    pub async fn turn_start(
        &self,
        thread_id: &str,
        message: &str,
        model: &str,
        access: Access<'_>,
        provider: Option<&ProviderConfig>,
        rpc_timeout: Duration,
    ) -> Result<String, ClaudeError> {
        let input = json!([{ "type": "text", "text": message }]);
        self.turn_start_with_input(thread_id, input, model, access, provider, rpc_timeout).await
    }

    pub(super) async fn turn_start_with_input(
        &self,
        thread_id: &str,
        input: Json,
        model: &str,
        access: Access<'_>,
        provider: Option<&ProviderConfig>,
        rpc_timeout: Duration,
    ) -> Result<String, ClaudeError> {
        let mut body = json!({ "threadId": thread_id, "input": input });
        if let Some(obj) = body.as_object_mut() {
            if !model.trim().is_empty() {
                obj.insert("model".to_string(), json!(model));
            }
            if let Access::Project(project) = access {
                obj.insert(
                    "cwd".to_string(),
                    json!(project.dir.to_string_lossy().as_ref()),
                );
                obj.insert(
                    "approvalPolicy".to_string(),
                    json!(approval_policy_for(project.mode)),
                );
                obj.insert("sandboxPolicy".to_string(), sandbox_policy_for(project));
            }
        }
        let result = self
            .request(METHOD_TURN_START, body, rpc_timeout)
            .await
            .map_err(|err| classify_app_server_error(&err.to_string(), model, provider))?;
        Ok(extract_turn_id(&result)
            .unwrap_or_else(|| format!("turn-{}", self.next_id.load(Ordering::Relaxed))))
    }

    pub async fn turn_steer(
        &self,
        thread_id: &str,
        expected_turn_id: Option<&str>,
        message: &str,
        rpc_timeout: Duration,
    ) -> Result<bool, ClaudeError> {
        let mut body = json!({
            "threadId": thread_id,
            "input": [{ "type": "text", "text": message }],
        });
        if let (Some(obj), Some(turn_id)) = (body.as_object_mut(), expected_turn_id) {
            obj.insert("expectedTurnId".to_string(), json!(turn_id));
        }
        match self.request(METHOD_TURN_STEER, body, rpc_timeout).await {
            Ok(_) => Ok(true),
            Err(err) if is_no_active_turn_error(&err.message) => Ok(false),
            Err(err) => Err(classify_app_server_error(&err.to_string(), "", None)),
        }
    }

    pub async fn turn_interrupt(
        &self,
        thread_id: &str,
        turn_id: Option<&str>,
        rpc_timeout: Duration,
    ) -> Result<(), ClaudeError> {
        let mut body = json!({ "threadId": thread_id });
        if let (Some(obj), Some(tid)) = (body.as_object_mut(), turn_id) {
            obj.insert("turnId".to_string(), json!(tid));
        }
        self.request(METHOD_TURN_INTERRUPT, body, rpc_timeout)
            .await
            .map(|_| ())
            .map_err(|err| ClaudeError::Reported(err.to_string()))
    }

    pub async fn model_list(&self, rpc_timeout: Duration) -> Result<Vec<String>, ClaudeError> {
        let result = self
            .request(
                METHOD_MODEL_LIST,
                json!({ "includeHidden": false }),
                rpc_timeout,
            )
            .await
            .map_err(|err| classify_app_server_error(&err.to_string(), "", None))?;
        Ok(parse_model_list_result(&result))
    }

    pub async fn read_rate_limits(
        &self,
        now_ms: u64,
        rpc_timeout: Duration,
    ) -> Result<Option<ProviderPlanUsage>, ClaudeError> {
        let result = self
            .request(METHOD_RATE_LIMITS_READ, json!({}), rpc_timeout)
            .await
            .map_err(|err| classify_app_server_error(&err.to_string(), "", None))?;
        let wrapped = json!({ "result": result });
        parse_rate_limits_rpc_message(&wrapped, now_ms)
            .map_err(|err| ClaudeError::Reported(err.to_string()))
    }

    pub fn shutdown_sync(&self) {
        self.alive.store(false, Ordering::SeqCst);
        if let Some(pid) = self.pid {
            terminate_process_tree(pid);
        }
        if let Ok(mut guard) = self.child.lock() {
            if let Some(mut child) = guard.take() {
                let _ = child.start_kill();
            }
        }
    }
}
