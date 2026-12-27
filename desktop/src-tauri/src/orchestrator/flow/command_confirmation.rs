use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tauri::{AppHandle, Manager};

use super::super::command_consent;
use super::super::error::FlowError;
use super::decisions::{record_decision_event, resume_with, DECISION_ANSWERED};
use crate::agents::Agent;
use crate::db::{DbError, DbState};
use crate::i18n::locale_from_app;
use crate::permissions::ExecutionOrigin;
use crate::state::{AppState, PendingDecision, RequestContext};

// Quanto um desfecho já conhecido espera pelos outros cartões do mesmo agente antes de seguir sozinho.
#[cfg(not(test))]
const BATCH_GRACE: Duration = Duration::from_secs(30);
#[cfg(test)]
const BATCH_GRACE: Duration = Duration::from_secs(4);

type Requester = (Agent, ExecutionOrigin);

struct HeldOutcome {
    id: u64,
    requester: Requester,
    decision: PendingDecision,
    answer: String,
    text: String,
}

#[derive(Default)]
struct BatchState {
    running: HashMap<u64, Requester>,
    held: Vec<HeldOutcome>,
}

// Cada retomada reenvia a conversa inteira ao modelo: vários cartões respondidos juntos viram um turno só.
#[derive(Default)]
pub struct ConfirmationBatches(Mutex<BatchState>);

impl ConfirmationBatches {
    fn lock(&self) -> MutexGuard<'_, BatchState> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn start(&self, id: u64, requester: &Requester) -> RunningConfirmation<'_> {
        self.lock().running.insert(id, requester.clone());
        RunningConfirmation { batches: self, id }
    }

    fn hold(&self, outcome: HeldOutcome) {
        self.lock().held.push(outcome);
    }

    fn is_running(&self, requester: &Requester) -> bool {
        self.lock().running.values().any(|running| running == requester)
    }

    fn is_last_held(&self, id: u64, requester: &Requester) -> bool {
        self.lock().held.iter().rfind(|held| held.requester == *requester).is_some_and(|held| held.id == id)
    }

    fn take(&self, requester: &Requester) -> Vec<HeldOutcome> {
        let mut state = self.lock();
        let (taken, kept) = std::mem::take(&mut state.held)
            .into_iter()
            .partition(|held| held.requester == *requester);
        state.held = kept;
        taken
    }
}

// Sai da conta ao fim da execução, inclusive se ela falhar ou for cancelada no meio.
struct RunningConfirmation<'a> {
    batches: &'a ConfirmationBatches,
    id: u64,
}

impl Drop for RunningConfirmation<'_> {
    fn drop(&mut self) {
        self.batches.lock().running.remove(&self.id);
    }
}

// Devolve `false` quando não havia confirmação pendente ou o desfecho ficou à espera dos outros cartões.
pub(super) async fn answer_confirmation(
    app: &AppHandle,
    state: &AppState,
    id: u64,
    decision: PendingDecision,
    answer: &str,
    recorded: serde_json::Value,
) -> Result<bool, FlowError> {
    let batches = &state.confirmation_batches;
    let Some(requester) = command_consent::requester(state, id)? else {
        return Ok(false);
    };
    let running = batches.start(id, &requester);
    let Some(answered) = command_consent::apply_answer(app, state, id, answer).await? else {
        return Ok(false);
    };
    record_decision_event(app, &decision, DECISION_ANSWERED, recorded);
    batches.hold(HeldOutcome {
        id,
        requester: requester.clone(),
        decision,
        answer: answer.to_string(),
        text: command_consent::resume_text(locale_from_app(app), &answered),
    });
    drop(running);
    if awaits_others(state, &requester)? {
        flush_after_grace(app, id, requester);
        return Ok(false);
    }
    resume_batch(app, state, &requester).await
}

// O usuário ignorou um cartão: se era o último em aberto, o que esperava por ele segue agora.
pub(super) fn dismiss_confirmation(app: &AppHandle, state: &AppState, id: u64) -> Result<(), FlowError> {
    let requester = command_consent::requester(state, id)?;
    command_consent::discard(state, id);
    let Some(requester) = requester else {
        return Ok(());
    };
    if !awaits_others(state, &requester)? {
        spawn_resume(app, requester);
    }
    Ok(())
}

fn awaits_others(state: &AppState, requester: &Requester) -> Result<bool, FlowError> {
    // Pendentes primeiro: quem sai deles já foi marcado como em execução.
    Ok(command_consent::has_pending_from(state, requester)? || state.confirmation_batches.is_running(requester))
}

fn flush_after_grace(app: &AppHandle, id: u64, requester: Requester) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(BATCH_GRACE).await;
        if app.state::<AppState>().confirmation_batches.is_last_held(id, &requester) {
            let _ = resume_batch(&app, &app.state::<AppState>(), &requester).await;
        }
    });
}

fn spawn_resume(app: &AppHandle, requester: Requester) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let _ = resume_batch(&app, &app.state::<AppState>(), &requester).await;
    });
}

// Quem pediu a confirmação precisa saber o desfecho: sem ele, a mesma ação pedida de novo parece ainda pendente.
async fn resume_batch(app: &AppHandle, state: &AppState, requester: &Requester) -> Result<bool, FlowError> {
    let mut held = state.confirmation_batches.take(requester);
    let text = held.iter().map(|outcome| outcome.text.as_str()).collect::<Vec<_>>().join("\n\n");
    let mut answers: Vec<String> = Vec::new();
    for outcome in &held {
        if !answers.contains(&outcome.answer) {
            answers.push(outcome.answer.clone());
        }
    }
    let Some(last) = held.pop() else {
        return Ok(false);
    };
    let decision = without_deleted_card(app, last.decision)?;
    let mut context = RequestContext::new(None, decision.item_id.clone(), decision.channel_id);
    context.same_instance = true;
    resume_with(app, state, decision, &answers.join(", "), &text, context).await?;
    Ok(true)
}

// O comando aprovado pode ter apagado o card da decisão: retomar dentro dele falharia.
fn without_deleted_card(app: &AppHandle, mut decision: PendingDecision) -> Result<PendingDecision, FlowError> {
    let Some(item_id) = decision.item_id.as_deref() else {
        return Ok(decision);
    };
    let db_state = app.state::<DbState>();
    if let Err(DbError::BacklogItemNotFound(_)) = db_state.require()?.read_card(decision.project_id, item_id) {
        decision.item_id = None;
    }
    Ok(decision)
}
