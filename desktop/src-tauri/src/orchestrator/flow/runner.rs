use tauri::{AppHandle, Manager};

use crate::agents::{Agent, Team};
use crate::claude::{LimitName, TurnActivity, TurnUsage, UsageLimit};
use crate::db::DbState;
use crate::events::VokiaEvent;
use crate::i18n::{self, locale_from_app};
use crate::session_key::SessionKey;
use crate::state::{AppState, RequestContext};
use crate::task::TaskOutcome;

use super::super::delegation_brief::{is_brief_of_kind, PLANNING_KIND};
use super::super::emit::{emit, emit_backlog_changed, reconcile_waiting};
use super::super::error::{FlowError, RequestOutcome};
use super::super::runs::{auto_pause_on_limit, begin_run, end_run, interrupt_paused_run, pause_run};
use super::batch::{
    self, close_branch, finish_item, flush_card_settlements_if_settled, mark_deferred_failed,
    mark_user_order, register_main_branch, release_branch, seal_batch, settle_or_defer_runs, BranchOutcome,
};
use super::chosen_worktree::remember_choice;
use super::exchange::{run_exchange, ExchangeRequest};
use super::job_queue::{combine_queued_jobs, drain_next_jobs_with_db, set_running_item};
use super::lifecycle::{report_failure, set_agents_idle};
use super::parallel::{run_parallel_item, ParallelItemRequest};
use super::waiting::drain_waiting;

// Cabeçalho do pedido "Executar" de um card, montado em src/features/backlog/runPrompt.ts (RUN_TITLE_PREFIX):
// é ele que aprova o plano proposto e tira o card do Backlog. Mudar um lado exige mudar o outro.
const RUN_ITEM_PREFIX: &str = "Execute o item ";
const BACKLOG_COLUMN: &str = "Backlog";
const PROPOSED_STATE: &str = "proposto";
const UNAPPROVED_STATES: [&str; 3] = ["triagem", "gerando", "proposto"];
const UNFINISHED_EXCHANGE: &str = "a troca terminou sem concluir";

// Pedido da vez na sessão: o primeiro vem de quem chamou, os seguintes saem da fila interna (às vezes combinados).
struct FlowJob {
    request: String,
    context: RequestContext,
    extra_run_ids: Vec<u64>,
}

impl FlowJob {
    fn item_id(&self) -> Option<&str> {
        self.context.item_id.as_deref()
    }

    fn take_run_ids(&mut self) -> Vec<u64> {
        self.context.run_id.into_iter().chain(self.extra_run_ids.drain(..)).collect()
    }
}

struct StepRun {
    exchange: Result<TaskOutcome, FlowError>,
    parallel_result: Option<String>,
    batch_finish: Option<(String, Option<TurnActivity>, Option<TurnUsage>)>,
    serial_worker: Option<Agent>,
}

struct Verdict {
    outcome: RequestOutcome,
    limit: Option<UsageLimit>,
    paused_mid_flow: bool,
    stopped: Option<String>,
    interrupted_by_user: bool,
}

pub(super) async fn run_flow(
    app: &AppHandle,
    state: &AppState,
    key: SessionKey,
    request: &str,
    context: RequestContext,
    team: &Team,
) -> Result<RequestOutcome, FlowError> {
    let parallel_run = context.run_id;
    let mut job = FlowJob {
        request: request.to_string(),
        context,
        extra_run_ids: Vec::new(),
    };
    let mut reported: Result<(), FlowError> = Ok(());
    let mut first: Option<RequestOutcome> = None;
    loop {
        let journal = match prepare_job(app, state, &key, &mut job, parallel_run) {
            Ok(journal) => journal,
            Err(error) => {
                let failed_item = job.item_id().map(str::to_string);
                let is_feedback = job.context.feedback;
                fail_job(app, state, &key, &mut job);
                if !is_feedback {
                    if let Some(item) = failed_item.as_deref() {
                        let _ = close_branch(state, key.project_id, item, true);
                        flush_card_settlements_if_settled(
                            app,
                            state,
                            key.project_id,
                            item,
                            Some(RequestOutcome::Failed),
                        );
                    }
                }
                if reported.is_ok() {
                    reported = Err(error);
                }
                first.get_or_insert(RequestOutcome::Failed);
                let drained = drain_next_jobs_with_db(app.state::<DbState>().db(), state, key.clone())?;
                if drained.is_empty() {
                    reconcile_waiting(app, state, key.project_id);
                    batch::flush_deferred_wake(app, state, key.project_id, &key.agent);
                    drain_waiting(app, state, key.project_id);
                    return reported.map(|()| first.unwrap_or(RequestOutcome::Failed));
                }
                let (next, extra_run_ids) = combine_queued_jobs(locale_from_app(app), drained);
                job = FlowJob {
                    request: next.text,
                    context: next.context,
                    extra_run_ids,
                };
                continue;
            }
        };
        let step = run_step(app, state, &key, &job, parallel_run, team).await;
        let verdict = judge(app, &key, &job, step.exchange, &mut reported);
        let is_limit_pause = verdict.limit.is_some();
        close_journal(app, &key, journal, &verdict, job.item_id())?;
        let run_ids = job.take_run_ids();
        let batch_id = job.context.batch;
        settle_or_defer_runs(app, state, key.project_id, &key.agent, job.item_id(), batch_id, &run_ids, verdict.outcome)?;
        if let Some((text, activity, usage)) = step.batch_finish {
            finish_item(app, state, team, batch_id, &key.agent, text, activity, usage);
        }
        first.get_or_insert(verdict.outcome);
        release_branch(
            app,
            state,
            team,
            &key,
            BranchOutcome {
                item_id: job.item_id(),
                channel_id: job.context.channel_id,
                stopped: verdict.stopped,
                paused: verdict.paused_mid_flow || is_limit_pause,
                parallel: job.context.parallel,
                batch: batch_id,
                parallel_result: step.parallel_result,
                reply_to: job.context.reply_to.as_ref(),
                awaits_return: job.context.awaits_return,
                planning: is_brief_of_kind(&job.request, PLANNING_KIND),
                feedback: job.context.feedback,
                interrupted_by_user: verdict.interrupted_by_user,
                serial_worker: step.serial_worker.as_ref(),
            },
        )
        .await;
        let drained = drain_next_jobs_with_db(app.state::<DbState>().db(), state, key.clone())?;
        if drained.is_empty() {
            if !is_limit_pause {
                reconcile_waiting(app, state, key.project_id);
                batch::flush_deferred_wake(app, state, key.project_id, &key.agent);
            }
            drain_waiting(app, state, key.project_id);
            return reported.map(|()| first.unwrap_or(RequestOutcome::Failed));
        }
        let (next, extra_run_ids) = combine_queued_jobs(locale_from_app(app), drained);
        job = FlowJob {
            request: next.text,
            context: next.context,
            extra_run_ids,
        };
    }
}

// A retomada continua no registro original: o started_at antigo mantém a janela do que já foi feito.
fn prepare_job(
    app: &AppHandle,
    state: &AppState,
    key: &SessionKey,
    job: &mut FlowJob,
    parallel_run: Option<u64>,
) -> Result<Option<i64>, FlowError> {
    if !job.context.feedback {
        start_item_work(app, key.project_id, job.item_id(), &job.request)?;
        if let Some(item_id) = job.item_id().filter(|_| is_explicit_run(&job.request)) {
            mark_user_order(state, key.project_id, item_id)?;
        }
    }
    set_running_item(state, key, job.item_id())?;
    if !job.context.feedback {
        register_main_branch(state, key.project_id, job.item_id())?;
    }
    let journal_run = if job.context.parallel {
        job.context.run_id.or(parallel_run)
    } else {
        job.context.run_id
    };
    let journal = match job.context.resumed_run.take() {
        Some(id) => Some(id),
        None => begin_run(app, key, &job.request, job.item_id(), journal_run)?,
    };
    // O aviso vai só no texto da troca: no registro ele voltaria repetido a cada retomada.
    if awaits_plan_approval(app, key.project_id, job)? {
        job.request.push_str("\n\n");
        job.request.push_str(i18n::text(locale_from_app(app), "orchestrator.wake.planAwaitsApproval"));
    }
    Ok(journal)
}

fn awaits_plan_approval(app: &AppHandle, project_id: i64, job: &FlowJob) -> Result<bool, FlowError> {
    let Some(item_id) = job.item_id() else {
        return Ok(false);
    };
    if is_explicit_run(&job.request) {
        return Ok(false);
    }
    Ok(app.state::<DbState>().require()?.has_proposed_plan(project_id, item_id)?)
}

fn is_explicit_run(request: &str) -> bool {
    request.trim_start().starts_with(RUN_ITEM_PREFIX)
}

fn fail_job(app: &AppHandle, state: &AppState, key: &SessionKey, job: &mut FlowJob) {
    let failed_runs = job.take_run_ids();
    let item_id = job.item_id();
    let batch = job.context.batch;
    let _ = settle_or_defer_runs(app, state, key.project_id, &key.agent, item_id, batch, &failed_runs, RequestOutcome::Failed);
    if let Some(batch_id) = batch {
        mark_deferred_failed(state, key.project_id, item_id, Some(batch_id));
        seal_batch(app, state, batch_id);
    }
}

async fn run_step(
    app: &AppHandle,
    state: &AppState,
    key: &SessionKey,
    job: &FlowJob,
    parallel_run: Option<u64>,
    team: &Team,
) -> StepRun {
    let context = &job.context;
    if let Err(error) = remember_choice(app, key.project_id, context) {
        return StepRun { exchange: Err(error), parallel_result: None, batch_finish: None, serial_worker: None };
    }
    if !context.parallel {
        let exchange = run_exchange(
            app,
            state,
            key.clone(),
            team,
            ExchangeRequest {
                request: &job.request,
                item_id: job.item_id(),
                channel_id: context.channel_id,
                run_id: context.run_id,
                reply_to: context.reply_to.as_ref(),
                awaits_return: context.awaits_return,
                user_authored: context.user_authored,
            },
        )
        .await;
        return match exchange {
            Ok(done) => StepRun {
                exchange: Ok(done.outcome),
                parallel_result: None,
                batch_finish: None,
                serial_worker: done.serial_worker,
            },
            Err(error) => StepRun {
                exchange: Err(error),
                parallel_result: None,
                batch_finish: None,
                serial_worker: None,
            },
        };
    }
    let run_id = context.run_id.or(parallel_run);
    let item = run_parallel_item(
        app,
        state,
        ParallelItemRequest {
            key: key.clone(),
            request: &job.request,
            item_id: job.item_id(),
            channel_id: context.channel_id,
            run_id,
            batch: context.batch,
            reply_to: context.reply_to.as_ref(),
            feedback: context.feedback,
        },
        team,
    )
    .await;
    let in_batch = context.batch.is_some();
    match item {
        Ok((outcome, reply)) if in_batch => StepRun {
            exchange: Ok(outcome),
            parallel_result: None,
            batch_finish: Some((reply.text, reply.activity, reply.usage)),
            serial_worker: None,
        },
        Ok((outcome, reply)) => StepRun {
            exchange: Ok(outcome),
            parallel_result: Some(reply.text),
            batch_finish: None,
            serial_worker: None,
        },
        Err(error) => StepRun {
            batch_finish: in_batch.then(|| (error.to_string(), None, None)),
            exchange: Err(error),
            parallel_result: None,
            serial_worker: None,
        },
    }
}

// Traduz o resultado da troca no desfecho do pedido; falhas que já viram alerta ou evento ficam em `reported`.
fn judge(
    app: &AppHandle,
    key: &SessionKey,
    job: &FlowJob,
    exchange: Result<TaskOutcome, FlowError>,
    reported: &mut Result<(), FlowError>,
) -> Verdict {
    let interrupted_by_user = matches!(&exchange, Err(error) if error.is_interrupted());
    let stopped = match &exchange {
        Ok(TaskOutcome::Finished) => None,
        Ok(_) => Some(UNFINISHED_EXCHANGE.to_string()),
        Err(error) => Some(error.user_message_in(locale_from_app(app)).lines().next().unwrap_or_default().to_string()),
    };
    let (outcome, limit, paused_mid_flow) = match exchange {
        Ok(TaskOutcome::Finished) => (RequestOutcome::Finished, None, false),
        Ok(TaskOutcome::Paused) => (RequestOutcome::Paused, None, true),
        Ok(_) => (RequestOutcome::Failed, None, false),
        Err(error) if error.is_limit() && auto_pause_on_limit(app) => {
            let limit = error.usage_limit().unwrap_or(UsageLimit {
                window: LimitName::FiveHour,
                resets_at: 0,
            });
            (RequestOutcome::Paused, Some(limit), false)
        }
        Err(error) if error.is_limit() => {
            take_first_error(reported, set_agents_idle(app, key.project_id));
            let limit_info = error.usage_limit();
            let _ = emit(
                app,
                VokiaEvent::UsageLimitFailed {
                    agent: key.agent.clone(),
                    project_id: key.project_id,
                    window: limit_info.map(|l| l.window),
                    resets_at: limit_info.map(|l| l.resets_at).filter(|&r| r > 0),
                    message: error.user_message_in(locale_from_app(app)),
                    channel_id: job.context.channel_id,
                    item_id: job.context.item_id.clone(),
                },
            );
            (RequestOutcome::Failed, None, false)
        }
        Err(error) => {
            take_first_error(reported, report_failure(app, key.project_id, &error));
            (RequestOutcome::Failed, None, false)
        }
    };
    Verdict {
        outcome,
        limit,
        paused_mid_flow,
        stopped,
        interrupted_by_user,
    }
}

fn take_first_error(reported: &mut Result<(), FlowError>, next: Result<(), FlowError>) {
    if reported.is_ok() {
        *reported = next;
    }
}

fn close_journal(
    app: &AppHandle,
    key: &SessionKey,
    journal: Option<i64>,
    verdict: &Verdict,
    item_id: Option<&str>,
) -> Result<(), FlowError> {
    if let Some(limit) = verdict.limit {
        pause_run(app, key, journal, limit, item_id)
    } else if verdict.paused_mid_flow {
        interrupt_paused_run(app, key, journal, item_id)
    } else {
        end_run(app, journal)
    }
}

// Começar a executar um card ou etapa o põe em In progress com as etiquetas de andamento; o quadro é avisado na hora.
// Cards em A fazer (Backlog), triagem ou com plano não aprovado permanecem onde estão até aprovação ou pedido explícito de execução.
fn start_item_work(
    app: &AppHandle,
    project_id: i64,
    item_id: Option<&str>,
    request: &str,
) -> Result<(), FlowError> {
    let Some(item_id) = item_id else {
        return Ok(());
    };
    let card_start = |source| FlowError::CardStart {
        item_id: item_id.to_string(),
        source,
    };
    let state = app.state::<DbState>();
    let db = state.require().map_err(card_start)?;
    if let Ok(card) = db.read_card(project_id, item_id) {
        let explicit_run = is_explicit_run(request);
        if card.state == PROPOSED_STATE && explicit_run {
            let _ = db.approve_proposed_plan(project_id, item_id);
        } else {
            // O plano gravado por save_item_plan não muda o estado do card: a proposta em aberto está em item_plans.
            let unapproved = UNAPPROVED_STATES.contains(&card.state.as_str())
                || (!explicit_run && db.has_proposed_plan(project_id, &card.id).map_err(card_start)?);
            let in_backlog = card.column.as_deref() == Some(BACKLOG_COLUMN);
            if unapproved || (in_backlog && !explicit_run) {
                return Ok(());
            }
        }
    }
    db.start_card(project_id, item_id).map_err(card_start)?;
    emit_backlog_changed(app, project_id)
}
