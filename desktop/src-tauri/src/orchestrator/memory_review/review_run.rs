use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::atomic::AtomicU32;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::claude::{Access, Reply, TurnUsage};
use crate::db::{Db, DbState, NewUsageRecord, UsageOutcome, LEARNING_MODE_OFF};
use crate::events::{Speaker, VokiaEvent};
use crate::permissions::{PermissionBroker, PermissionGate};
use crate::providers::ProviderRegistry;
use crate::session_key::SessionKey;
use crate::state::AppState;

use super::dedup::stale_evidence_first;
use super::cleanup::propose_stale_memory_cleanup;
use super::guard::{now_millis_i64, try_acquire_review_guard};
use crate::commands::learning::emit_learning_changed;
use super::limits::retry_delay_ms;
use super::parse::{parse_review_response, ParsedReviewOutput};
use super::persist::{persist_review_output, ReviewProvenance, ReviewTarget};
use super::prompt::build_review_prompt;
use super::provider_pick::{BasicProviderCandidate, ProviderSelectionResult, select_basic_provider_candidate};
use super::scheduling::capture_review_snapshot;
use super::skills::list_local_skills;
use super::super::adapters::ProviderAdapter;
use super::super::agent_session::AgentCall;
use super::super::console::ConsoleSink;
use super::super::emit::{emit, emit_feed_note, now_millis};
use super::super::error::FlowError;
use super::super::fallback::{load_global_active_llm, resolve_program_for};
use super::trigger::{PreCapturedSnapshot, ReviewOutcome, ReviewTrigger};

const USAGE_ORIGIN: &str = "background";
// O modelo básico recusado pela conta não volta a ser tentado tão cedo: a recusa é de plano, não passageira.
const UNAVAILABLE_MODEL_COOLDOWN: Duration = Duration::from_secs(6 * 60 * 60);

pub async fn run_memory_review_for_project(
    app: &AppHandle,
    project_id: i64,
    trigger: ReviewTrigger,
    agent: Option<&str>,
    card_id: Option<&str>,
    snapshot: Option<PreCapturedSnapshot>,
) -> Result<ReviewOutcome, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let mode = db.learning_mode().map_err(|e| e.to_string())?;
    if mode == LEARNING_MODE_OFF {
        return Ok(ReviewOutcome::skipped("skipped_off"));
    }
    let now_ms = now_millis_i64();
    let state = db.get_learning_review_state(project_id).unwrap_or_default();
    if trigger.waits_after_failure() && now_ms < state.retry_after {
        return Ok(ReviewOutcome::skipped("postponed_after_failure"));
    }
    if propose_stale_memory_cleanup(db, project_id, now_ms).is_ok_and(|created| created > 0) {
        emit_learning_changed(app, project_id);
    }
    let app_state = app.state::<AppState>();
    let Some(_guard) = try_acquire_review_guard(&app_state.memory_review_active) else {
        return Ok(ReviewOutcome::skipped("skipped_busy"));
    };
    let snap = snapshot.unwrap_or_else(|| capture_review_snapshot(db, project_id));
    if snap.messages.is_empty() && snap.work_steps.is_empty() {
        // Zera a contagem de turnos: sem isto a cadência voltaria a cada turno só para não achar nada.
        let _ = db.mark_learning_review_completed(project_id, snap.last_message_id, snap.last_step_id, now_ms);
        return Ok(ReviewOutcome::skipped("skipped_no_signal"));
    }
    let candidate = match pick_candidate(app, &app_state) {
        Ok(candidate) => candidate,
        Err(skipped) => return Ok(skipped),
    };

    let project_path = db.project(project_id).ok().map(|p| PathBuf::from(p.path));
    let app_data_dir = app.path().app_data_dir().ok();
    let memories = stale_evidence_first(db, project_id, db.list_project_memories(project_id).unwrap_or_default());
    let local_skills = list_local_skills(project_path.as_deref(), app_data_dir.as_deref());
    let prompt = build_review_prompt(crate::i18n::locale_from_db(db), &memories, &snap.messages, &snap.work_steps, &local_skills, card_id, agent);
    let parsed = match request_review(app, &app_state, &candidate, project_id, &prompt, agent).await {
        Ok(parsed) => parsed,
        Err(skipped) => {
            let retry_after = now_millis_i64() + retry_delay_ms(state.failed_attempts);
            let _ = db.mark_learning_review_failed(project_id, retry_after);
            return Ok(skipped);
        }
    };

    let (created_suggestions, auto_applied) = persist_review_output(
        ReviewTarget {
            db,
            project_id,
            project_path: project_path.as_deref(),
            app_data_dir: app_data_dir.as_deref(),
        },
        &mode,
        &parsed,
        ReviewProvenance {
            source_agent: agent,
            source_card_id: card_id,
            provider_id: Some(&candidate.provider.id),
            model: Some(&candidate.model),
            now_ms,
        },
    )?;
    let _ = db.mark_learning_review_completed(project_id, snap.last_message_id, snap.last_step_id, now_ms);
    announce_results(app, db, project_id, trigger, created_suggestions, auto_applied);

    Ok(ReviewOutcome {
        status: "completed".to_string(),
        created_suggestions,
        auto_applied,
        provider_id: Some(candidate.provider.id),
        model: Some(candidate.model),
    })
}

// Provedor no limite de uso adia em silêncio, sem marcar erro nele.
fn pick_candidate(app: &AppHandle, app_state: &AppState) -> Result<BasicProviderCandidate, ReviewOutcome> {
    let providers = app.state::<ProviderRegistry>();
    let global_active = load_global_active_llm(app);
    let is_cooling = |cli: &str, model: &str| {
        app_state.cooldowns.lock().unwrap_or_else(|e| e.into_inner()).is_cooling(cli, model)
    };
    match select_basic_provider_candidate(&providers, &app_state.usage, global_active.as_ref(), crate::usage::now_millis(), is_cooling) {
        ProviderSelectionResult::Selected(candidate) => Ok(candidate),
        ProviderSelectionResult::PostponedUsageLimit => Err(ReviewOutcome::skipped("postponed_usage_limit")),
        ProviderSelectionResult::NoEnabledProvider => Err(ReviewOutcome::skipped("postponed_no_provider")),
    }
}

async fn request_review(
    app: &AppHandle,
    app_state: &AppState,
    candidate: &BasicProviderCandidate,
    project_id: i64,
    prompt: &str,
    agent: Option<&str>,
) -> Result<ParsedReviewOutput, ReviewOutcome> {
    let started = Instant::now();
    let (result, spent) = execute_toolless_basic_review(app, app_state, candidate, prompt).await;
    for usage in spent {
        record_review_usage(app, project_id, candidate, usage, started, UsageOutcome::Failed);
    }
    let reply = match result {
        Ok(reply) => {
            if let Some(usage) = reply.usage.clone() {
                record_review_usage(app, project_id, candidate, usage, started, UsageOutcome::Ok);
            }
            reply
        }
        Err(err) if err.is_model_unavailable() => {
            crate::diagnostics::log_warn!("[memory_review] modelo indisponível, ignorado por um tempo: {err}");
            let mut cooldowns = app_state.cooldowns.lock().unwrap_or_else(|e| e.into_inner());
            cooldowns.mark(&candidate.provider.id, &candidate.model, UNAVAILABLE_MODEL_COOLDOWN);
            return Err(ReviewOutcome::skipped("postponed_model_unavailable"));
        }
        Err(err) => {
            crate::diagnostics::log_warn!("[memory_review] execução discreta falhou: {err}");
            let agent_tag = agent.map(|a| format!(" [agent:{a}]")).unwrap_or_default();
            let _ = emit(app, VokiaEvent::Error { message: format!("[memory_review]{agent_tag} {err}") });
            return Err(ReviewOutcome::skipped("failed"));
        }
    };
    parse_review_response(&reply.text).map_err(|err| {
        crate::diagnostics::log_warn!("[memory_review] JSON ignorado: {err}");
        ReviewOutcome::skipped("failed")
    })
}

fn record_review_usage(
    app: &AppHandle,
    project_id: i64,
    candidate: &BasicProviderCandidate,
    mut usage: TurnUsage,
    started: Instant,
    outcome: UsageOutcome,
) {
    usage.provider = Some(candidate.provider.id.clone());
    if usage.model.as_deref().is_none_or(|model| model.trim().is_empty()) {
        usage.model = Some(candidate.model.clone());
    }
    let agent = Agent::ember();
    let elapsed = started.elapsed().as_millis() as u64;
    let record =
        NewUsageRecord::from_turn_usage(now_millis_i64(), Some(project_id), None, agent.as_str(), USAGE_ORIGIN, &usage, elapsed)
            .with_outcome(outcome);
    if let Some(db) = app.state::<DbState>().db() {
        let _ = db.record_usage(&record);
    }
}

fn announce_results(
    app: &AppHandle,
    db: &Db,
    project_id: i64,
    trigger: ReviewTrigger,
    created_suggestions: usize,
    auto_applied: usize,
) {
    if created_suggestions > 0 {
        let pending_count = db.count_pending_learning_suggestions(Some(project_id)).unwrap_or(created_suggestions);
        let _ = emit(
            app,
            VokiaEvent::LearningSuggestionsChanged { project_id, pending_count, new_count: created_suggestions },
        );
    }
    if auto_applied > 0 {
        let locale = crate::i18n::locale_from_app(app);
        let count_text = auto_applied.to_string();
        let note_text = crate::i18n::format(
            locale,
            "memoryReview.autoAppliedNote",
            &[("count", &count_text), ("trigger", trigger.as_str())],
        );
        let _ = emit_feed_note(
            app,
            project_id,
            Speaker::Agent(Agent::ember()),
            &note_text,
            now_millis().unwrap_or(0),
        );
    }
}

pub(super) async fn execute_toolless_basic_review(
    app: &AppHandle,
    state: &AppState,
    candidate: &BasicProviderCandidate,
    prompt: &str,
) -> (Result<Reply, FlowError>, Vec<TurnUsage>) {
    let agent = Agent::ember();
    let (program, user_args) =
        match resolve_program_for(crate::i18n::locale_from_app(app), &agent, &candidate.provider.default_command) {
            Ok(resolved) => resolved,
            Err(error) => return (Err(error), Vec::new()),
        };
    let adapter = ProviderAdapter::from_config(candidate.provider.clone());
    let broker = PermissionBroker::default();
    let granted = std::sync::Arc::new(std::sync::Mutex::new(HashSet::new()));
    let gate = PermissionGate {
        app,
        broker: &broker,
        agent: agent.clone(),
        project_id: 0,
        item_id: None,
        room_id: None,
        granted: &granted,
        grant_per_session: false,
    };
    let pid = AtomicU32::new(0);
    let console = ConsoleSink::new(
        app,
        SessionKey {
            project_id: 0,
            agent,
        },
        None,
    );
    let locale = crate::i18n::locale_from_app(app);
    let call = AgentCall::for_text_ask(
        adapter.clone(),
        program,
        user_args,
        crate::i18n::text(locale, "memoryReview.silentReviewerSystem").to_string(),
        candidate.model.clone(),
    );
    let reply = adapter
        .run_fresh(
            Access::TextOnly,
            gate,
            &pid,
            &call,
            prompt,
            &console,
            state.sessions.adapters(),
        )
        .await
        .map_err(FlowError::Claude);
    (reply, call.take_spent())
}
