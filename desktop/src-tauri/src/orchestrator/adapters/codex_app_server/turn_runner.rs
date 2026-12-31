use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::PoisonError;
use std::time::{Duration, Instant};

use tokio::time::timeout;

use crate::agents::Agent;
use crate::claude::{Access, ClaudeError, Reply};
use crate::mcp::McpSession;
use crate::orchestrator::session_pool::NO_PID;
use crate::permissions::PermissionGate;
use crate::providers::ProviderConfig;
use crate::session_key::SessionKey;

use super::super::turn_session::TurnSession;
use super::super::ConsoleSink;
use crate::steering::SteerInbox;
use super::collector::CumulativeTokenCheckpoint;
use super::errors::{enrich_code_mode_error, is_thread_not_found_error};
use super::process::{CodexIdleConfig, ServerKey};
use super::sessions::{CodexIdleSessions, CodexThreadEntry, ThreadLifecycleState};
use super::thread_params::ThreadParams;

const THREAD_CLOSE_TIMEOUT: Duration = Duration::from_secs(5);

/// Testa conectividade com `codex app-server` executando handshake + `model/list` + turno ping leve.
pub async fn test_connection(
    program: &Path,
    user_args: &[String],
    model: &str,
    provider: &ProviderConfig,
    limit: Duration,
) -> Result<String, ClaudeError> {
    let sessions = CodexIdleSessions::with_config(CodexIdleConfig {
        handshake_timeout: limit,
        rpc_timeout: limit,
        ..CodexIdleConfig::default()
    });
    let pid = AtomicU32::new(NO_PID);
    let result = timeout(
        limit,
        sessions.run_ephemeral_turn(
            program,
            user_args,
            "",
            model,
            Access::TextOnly,
            "Responda apenas OK.",
            Some(provider),
            None,
            None,
            &pid,
            None,
            TurnSession::default(),
        ),
    )
    .await;
    sessions.shutdown_all_sync();
    match result {
        Ok(Ok(reply)) => Ok(reply.text),
        Ok(Err(err)) => Err(err),
        Err(_) => Err(ClaudeError::Timeout(limit)),
    }
}
impl CodexIdleSessions {
    /// Executa um turno persistente reutilizando o `codex app-server` compartilhado e
    /// retomando o `thread_id` (em memória ou persistido no SQLite) via `thread/resume`.
    #[allow(clippy::too_many_arguments)]
    pub async fn run_persistent_turn(
        &self,
        session_key: SessionKey,
        item_id: Option<String>,
        program: &Path,
        user_args: &[String],
        role: &str,
        model: &str,
        access: Access<'_>,
        opening_message: &str,
        follow_up_message: &str,
        persisted_thread_id: Option<&str>,
        provider: Option<&ProviderConfig>,
        mcp: Option<&McpSession>,
        gate: Option<&PermissionGate<'_>>,
        pid_slot: &AtomicU32,
        console: Option<&ConsoleSink<'_>>,
        inbox: Option<&mut SteerInbox>,
    ) -> Result<Reply, ClaudeError> {
        let server_key = ServerKey::new(program, user_args);
        let client = self.ensure_server(&server_key, None).await?;
        if let Some(pid) = client.pid() {
            pid_slot.store(pid, Ordering::SeqCst);
        }

        let cwd = match access {
            Access::Project(project) => Some(project.dir.to_path_buf()),
            Access::TextOnly | Access::Isolated => None,
        };

        let existing_entry = self
            .threads
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&session_key)
            .cloned();

        let compatible_existing = existing_entry.filter(|entry| {
            entry.server_key == server_key
                && entry.model == model
                && entry.item_id == item_id
                && entry.cwd == cwd
        });

        let candidate_thread_id: Option<String> = compatible_existing
            .as_ref()
            .map(|e| e.thread_id.clone())
            .or_else(|| {
                persisted_thread_id
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            });

        let already_loaded_in_server = compatible_existing
            .as_ref()
            .is_some_and(|e| e.state != ThreadLifecycleState::Unloaded);

        let thread_params = ThreadParams {
            model,
            role,
            access,
            provider,
            mcp,
        };

        let (thread_id, resumed_existing, initial_checkpoint) =
            if let Some(tid) = candidate_thread_id {
                if already_loaded_in_server {
                    let cp = compatible_existing
                        .as_ref()
                        .map(|e| e.cumulative_usage)
                        .unwrap_or_default();
                    (tid, true, cp)
                } else {
                    match client
                        .thread_resume(&tid, &thread_params, self.config.rpc_timeout)
                        .await
                    {
                        Ok(resumed_id) => {
                            let cp = compatible_existing
                                .as_ref()
                                .map(|e| e.cumulative_usage)
                                .unwrap_or_default();
                            (resumed_id, true, cp)
                        }
                        Err(err) if is_thread_not_found_error(&err.to_string()) => {
                            let fresh_id = client
                                .thread_start(&thread_params, self.config.rpc_timeout)
                                .await?;
                            (fresh_id, false, CumulativeTokenCheckpoint::default())
                        }
                        Err(err) => return Err(err),
                    }
                }
            } else {
                let fresh_id = client
                    .thread_start(&thread_params, self.config.rpc_timeout)
                    .await?;
                (fresh_id, false, CumulativeTokenCheckpoint::default())
            };

        let prompt = if resumed_existing {
            follow_up_message
        } else {
            opening_message
        };

        // Registra a thread em estado inicial (New ou Resumed) antes de iniciar o turno.
        {
            let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            threads.insert(
                session_key.clone(),
                CodexThreadEntry {
                    key: session_key.clone(),
                    server_key: server_key.clone(),
                    thread_id: thread_id.clone(),
                    state: if resumed_existing {
                        ThreadLifecycleState::Resumed
                    } else {
                        ThreadLifecycleState::New
                    },
                    item_id: item_id.clone(),
                    cwd: cwd.clone(),
                    model: model.to_string(),
                    active_turn_id: None,
                    pending_approvals: 0,
                    open_questions: 0,
                    background_terminals: 0,
                    last_used: Instant::now(),
                    cumulative_usage: initial_checkpoint,
                },
            );
        }

        let mut events_rx = client.register_thread_listener(&thread_id);
        let turn_id = match client
            .turn_start(
                &thread_id,
                prompt,
                model,
                access,
                provider,
                self.config.rpc_timeout,
            )
            .await
        {
            Ok(id) => id,
            Err(err) => {
                client.unregister_thread_listener(&thread_id);
                return Err(enrich_code_mode_error(err, program, model));
            }
        };

        // Marca thread como ativa (nunca será descarregada enquanto active_turn_id = Some).
        {
            let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(entry) = threads.get_mut(&session_key) {
                entry.state = ThreadLifecycleState::Active;
                entry.active_turn_id = Some(turn_id.clone());
                entry.last_used = Instant::now();
            }
        }

        let turn_result = self
            .drive_turn_loop(
                &client,
                &session_key,
                &thread_id,
                Some(&turn_id),
                &mut events_rx,
                inbox,
                access,
                provider,
                model,
                initial_checkpoint,
                gate,
                console,
            )
            .await;

        client.unregister_thread_listener(&thread_id);
        pid_slot.store(NO_PID, Ordering::SeqCst);

        let finished_at = Instant::now();
        {
            let mut threads = self.threads.lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(entry) = threads.get_mut(&session_key) {
                entry.active_turn_id = None;
                entry.last_used = finished_at;
                entry.state = ThreadLifecycleState::Idle;
                if let Ok((_, checkpoint, bg)) = &turn_result {
                    entry.cumulative_usage = *checkpoint;
                    entry.background_terminals = *bg;
                }
            }
        }
        self.touch_server(&server_key, finished_at).await;

        turn_result.map(|(reply, _, _)| reply)
    }

    /// Executa um turno efêmero (ex.: modo `per_step` ou `TextOnly`) no `codex app-server`
    /// compartilhado e arquiva a thread ao finalizar para não acumular estado nem travar pastas,
    /// salvo quando `session.keep` pede para retomá-la no próximo turno.
    #[allow(clippy::too_many_arguments)]
    pub async fn run_ephemeral_turn(
        &self,
        program: &Path,
        user_args: &[String],
        role: &str,
        model: &str,
        access: Access<'_>,
        message: &str,
        provider: Option<&ProviderConfig>,
        mcp: Option<&McpSession>,
        gate: Option<&PermissionGate<'_>>,
        pid_slot: &AtomicU32,
        console: Option<&ConsoleSink<'_>>,
        session: TurnSession<'_>,
    ) -> Result<Reply, ClaudeError> {
        self.run_ephemeral_turn_with_steer(
            program,
            user_args,
            role,
            model,
            access,
            message,
            provider,
            mcp,
            gate,
            pid_slot,
            console,
            session,
            None,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    pub async fn run_ephemeral_turn_with_steer(
        &self,
        program: &Path,
        user_args: &[String],
        role: &str,
        model: &str,
        access: Access<'_>,
        message: &str,
        provider: Option<&ProviderConfig>,
        mcp: Option<&McpSession>,
        gate: Option<&PermissionGate<'_>>,
        pid_slot: &AtomicU32,
        console: Option<&ConsoleSink<'_>>,
        session: TurnSession<'_>,
        inbox: Option<&mut SteerInbox>,
    ) -> Result<Reply, ClaudeError> {
        let server_key = ServerKey::new(program, user_args);
        let client = self.ensure_server(&server_key, None).await?;
        if let Some(pid) = client.pid() {
            pid_slot.store(pid, Ordering::SeqCst);
        }

        let thread_params = ThreadParams {
            model,
            role,
            access,
            provider,
            mcp,
        };
        let thread_id = match session.resume {
            // Retomada recusada é perda de sessão: quem chamou reenvia a mensagem com o contexto de abertura.
            Some(kept) => client
                .thread_resume(kept, &thread_params, self.config.rpc_timeout)
                .await
                .map_err(|error| ClaudeError::SessionClosed(error.to_string()))?,
            None => client.thread_start(&thread_params, self.config.rpc_timeout).await?,
        };
        let counted = self
            .kept_usage
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&thread_id)
            .unwrap_or_default();

        let mut events_rx = client.register_thread_listener(&thread_id);
        let started: Result<Option<String>, ClaudeError> = match session.command {
            Some(command) => client
                .start_command(&thread_id, command, &thread_params, self.config.rpc_timeout)
                .await
                .map(|()| None),
            None => client
                .turn_start(&thread_id, message, model, access, provider, self.config.rpc_timeout)
                .await
                .map(Some),
        };

        let ephemeral_key = SessionKey {
            project_id: 0,
            agent: Agent::ember(),
        };

        let result = match started {
            Ok(turn_id) => {
                self.drive_turn_loop(
                    &client,
                    &ephemeral_key,
                    &thread_id,
                    turn_id.as_deref(),
                    &mut events_rx,
                    inbox,
                    access,
                    provider,
                    model,
                    counted,
                    gate,
                    console,
                )
                .await
            }
            Err(err) => Err(err),
        };

        client.unregister_thread_listener(&thread_id);
        let kept = session.keep && (result.is_ok() || session.resume.is_some());
        if kept {
            let usage = result.as_ref().map_or(counted, |(_, checkpoint, _)| *checkpoint);
            self.kept_usage
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(thread_id.clone(), usage);
            let _ = client.thread_unsubscribe(&thread_id, THREAD_CLOSE_TIMEOUT).await;
        } else {
            let _ = client.thread_archive(&thread_id, THREAD_CLOSE_TIMEOUT).await;
        }
        pid_slot.store(NO_PID, Ordering::SeqCst);
        self.touch_server(&server_key, Instant::now()).await;

        result.map(|(mut reply, _, _)| {
            reply.session_id = kept.then_some(thread_id);
            reply
        })
    }
}
