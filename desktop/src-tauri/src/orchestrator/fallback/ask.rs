use super::super::adapters::ProviderAdapter;
use super::super::console::ConsoleSink;
use super::super::emit::emit;
use super::super::error::FlowError;
use super::candidates::{no_provider_error, resolve_candidates};
use super::cooldown::{
    emit_overrides_changed, mark_cooldown, now_millis_u64, schedule_limit_return,
};
use super::model::{LlmTarget, ResolvedCandidate};
use super::settings::{load_global_active_llm, load_global_fallback};
use crate::agents::Agent;
use crate::agents::AgentProfile;
use crate::claude;
use crate::claude::Access;
use crate::claude::Reply;
use crate::db::DbState;
use crate::db::SETTING_ACTIVE_LLM;
use crate::events::VokiaEvent;
use crate::i18n::{self, Locale};
use crate::permissions::PermissionBroker;
use crate::permissions::PermissionGate;
use crate::providers::ProviderProtocol;
use crate::providers::ProviderRegistry;
use crate::state::AppState;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicU32;
use tauri::AppHandle;
use tauri::Manager;

pub fn resolve_program_for(
    locale: Locale,
    agent: &Agent,
    command: &str,
) -> Result<(PathBuf, Vec<String>), FlowError> {
    let parts = shlex::split(command.trim()).ok_or_else(|| {
        FlowError::CliUnavailable(i18n::format(
            locale,
            "fallback.invalidCommand",
            &[("agent", &agent.to_string()), ("command", command)],
        ))
    })?;
    let Some((bin, args)) = parts.split_first() else {
        return Err(FlowError::CliUnavailable(i18n::format(
            locale,
            "fallback.emptyCommand",
            &[("agent", &agent.to_string())],
        )));
    };
    let program = which::which(bin).map_err(|_| {
        FlowError::CliUnavailable(i18n::format(
            locale,
            "fallback.cliNotFound",
            &[("bin", bin), ("command", command)],
        ))
    })?;
    Ok((program, args.to_vec()))
}

/// Desativa automaticamente um provedor com erro de assinatura/pagamento/autenticação,
/// limpa overrides e ativo global que apontavam para ele e notifica a interface.
pub fn handle_provider_auth_or_billing(
    app: &AppHandle,
    state: &AppState,
    provider_id: &str,
    reason: &str,
) {
    let label = if let Some(providers) = app.try_state::<ProviderRegistry>() {
        match providers.set_enabled(provider_id, false, Some(reason)) {
            Ok(updated) => updated.label,
            Err(_) => provider_id.to_string(),
        }
    } else {
        provider_id.to_string()
    };

    let cleared_override = {
        let mut overrides = state
            .temporary_overrides
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let before = overrides.len();
        overrides.retain(|_, ov| ov.cli != provider_id && ov.original_cli != provider_id);
        overrides.len() != before
    };
    if cleared_override {
        emit_overrides_changed(app, state);
    }

    if let Some(db_state) = app.try_state::<DbState>() {
        if let Some(db) = db_state.db() {
            if let Ok(settings) = db.load_settings() {
                if let Some(raw) = settings.get(SETTING_ACTIVE_LLM) {
                    if let Ok(target) = serde_json::from_str::<LlmTarget>(raw) {
                        if target.cli == provider_id {
                            let _ = db.save_setting(SETTING_ACTIVE_LLM, "");
                        }
                    }
                }
            }
        }
    }

    let _ = emit(
        app,
        VokiaEvent::ProviderDisabled {
            provider: provider_id.to_string(),
            label,
            reason: reason.to_string(),
        },
    );
    let _ = emit(app, VokiaEvent::ProvidersChanged);
}

// Só o Claude aceita um turno com todas as ferramentas desligadas. Nos outros, "só texto" é um sandbox de
// leitura, que ainda deixa o modelo abrir arquivos do computador.
fn runs_without_tools(candidate: &ResolvedCandidate) -> bool {
    candidate.provider.protocol == ProviderProtocol::ClaudeLive
}

// Para conteúdo de terceiros, que pode trazer instruções escondidas para o modelo.
pub(crate) async fn ask_without_tools(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    profile: &AgentProfile,
    message: &str,
    role: &str,
) -> Result<Reply, FlowError> {
    let candidates = text_candidates(app, state, agent, profile)?;
    let isolated: Vec<_> = candidates.into_iter().filter(runs_without_tools).collect();
    if isolated.is_empty() {
        let locale = i18n::locale_from_app(app);
        return Err(FlowError::CliUnavailable(i18n::text(locale, "orchestrator.noIsolatedProvider").to_string()));
    }
    ask_candidates(app, state, agent, isolated, message, role, Access::TextOnly, 0).await
}

fn text_candidates(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    profile: &AgentProfile,
) -> Result<Vec<ResolvedCandidate>, FlowError> {
    let providers = app.state::<ProviderRegistry>();
    let global_active = load_global_active_llm(app);
    let global_fallback = load_global_fallback(app);
    let candidates = resolve_candidates(
        agent,
        profile,
        &providers,
        state,
        global_active.as_ref(),
        &global_fallback,
        None,
    );
    if candidates.is_empty() {
        return Err(no_provider_error(app, &profile.name));
    }
    Ok(candidates)
}

pub(crate) async fn ask_with_fallback(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    profile: &AgentProfile,
    message: &str,
    role: &str,
) -> Result<Reply, FlowError> {
    let candidates = text_candidates(app, state, agent, profile)?;
    ask_candidates(
        app,
        state,
        agent,
        candidates,
        message,
        role,
        Access::TextOnly,
        0,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
async fn ask_candidates(
    app: &AppHandle,
    state: &AppState,
    agent: &Agent,
    candidates: Vec<ResolvedCandidate>,
    message: &str,
    role: &str,
    access: Access<'_>,
    project_id: i64,
) -> Result<Reply, FlowError> {
    let mut last_error: Option<FlowError> = None;
    for candidate in candidates {
        let res: Result<Reply, FlowError> =
            match (candidate.provider.protocol, access) {
                (ProviderProtocol::ClaudeLive, Access::TextOnly) => {
                    let (program, _) =
                        resolve_program_for(i18n::locale_from_app(app), agent, &candidate.command)?;
                    claude::ask(&program, message, role, &candidate.model)
                        .await
                        .map_err(FlowError::Claude)
                }
                _ => {
                    let (program, mut user_args) =
                        resolve_program_for(i18n::locale_from_app(app), agent, &candidate.command)?;
                    user_args.extend(candidate.provider.resolve_effort_args(
                        &candidate.model,
                        candidate.reasoning_effort.as_deref(),
                    ));
                    let adapter = ProviderAdapter::from_config(candidate.provider.clone());
                    let broker = PermissionBroker::default();
                    let granted = std::sync::Arc::new(std::sync::Mutex::new(HashSet::new()));
                    let gate = PermissionGate {
                        app,
                        broker: &broker,
                        agent: agent.clone(),
                        project_id,
                        item_id: None,
                        room_id: None,
                        granted: &granted,
                        grant_per_session: false,
                    };
                    let pid = AtomicU32::new(0);
                    let console = ConsoleSink::new(
                        app,
                        crate::session_key::SessionKey {
                            project_id,
                            agent: agent.clone(),
                        },
                        None,
                    );
                    let call = super::super::agent_session::AgentCall::for_text_ask(
                        adapter.clone(),
                        program,
                        user_args,
                        role.to_string(),
                        candidate.model.clone(),
                    );
                    adapter
                        .run_fresh(
                            access,
                            gate,
                            &pid,
                            &call,
                            message,
                            &console,
                            state.sessions.adapters(),
                        )
                        .await
                        .map_err(FlowError::Claude)
                }
            };

        match res {
            Ok(reply) => return Ok(reply),
            Err(error) if error.is_provider_disabled() => {
                let reason = error.auth_or_billing().map(|(_, r)| r).unwrap_or_else(|| {
                    i18n::text(i18n::locale_from_app(app), "fallback.authOrBillingFailed")
                        .to_string()
                });
                handle_provider_auth_or_billing(app, state, &candidate.cli, &reason);
                mark_cooldown(state, &candidate.cli, &candidate.model);
                last_error = Some(FlowError::ProviderDisabled {
                    provider: candidate.cli,
                    reason,
                });
            }
            Err(error) if error.is_limit() => {
                let resets_at = error.usage_limit().map(|l| l.resets_at).filter(|&r| r > 0);
                let entry = state.usage.mark_limit_reached(
                    &candidate.cli,
                    &candidate.model,
                    resets_at,
                    now_millis_u64(),
                );
                schedule_limit_return(app.clone(), entry.release_at_ms);
                mark_cooldown(state, &candidate.cli, &candidate.model);
                last_error = Some(error);
            }
            Err(error) if error.is_model_unavailable() => {
                mark_cooldown(state, &candidate.cli, &candidate.model);
                last_error = Some(error);
            }
            Err(error) => return Err(error),
        }
    }

    Err(last_error.unwrap_or_else(|| no_provider_error(app, agent.as_str())))
}
