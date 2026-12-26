use std::path::Path;

use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::DbState;
use crate::i18n::{self, locale_from_app, Locale};

use super::super::advisor_config::AdvisorMode;
use super::super::project_context::{load_project, project_dir_of};
use super::super::routing::{set_advisor_override, OverrideSource, StepOverride};
use super::consult::{consult, note, note_scoped, settings_of};
use super::context::{card_context, delegation_review_prompt, git_diff_summary};
use super::parse::{parse_advice, parse_delegation_review, DelegationVerdict, Verdict};
use super::triage::{describe_picks, StagePick};

const QA_MIN_EFFORT: i64 = 3;
const MAX_PASSAGE_CONTEXT_CHARS: usize = 1200;

pub(crate) struct DelegationReviewInput<'a> {
    pub project_id: i64,
    pub requester_name: &'a str,
    pub agent: &'a Agent,
    pub agent_name: &'a str,
    pub item_id: Option<&'a str>,
    pub channel_id: Option<i64>,
    pub request: &'a str,
    pub delivery: &'a str,
    pub activity_summary: Option<&'a str>,
    pub working_dir: Option<&'a Path>,
    pub round: u32,
    pub max_rounds: u32,
    pub previous_feedback: Option<&'a str>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DelegationReviewOutcome {
    Approved { summary: String },
    NeedsFix { summary: String, feedback: String },
}

pub(crate) fn max_review_rounds_for(app: &AppHandle, project_id: i64) -> u32 {
    let Ok(settings) = settings_of(app, project_id) else {
        return 0;
    };
    if settings.mode == AdvisorMode::Off || !settings.delegation_review {
        return 0;
    }
    settings.max_review_rounds
}

// Revisa a entrega de uma delegação antes de devolver o resultado ao agente chamador.
// Falha ou resposta fora de formato nunca barra a entrega (fail-open).
pub(crate) async fn review_delegation(
    app: &AppHandle,
    input: &DelegationReviewInput<'_>,
) -> Option<DelegationReviewOutcome> {
    if *input.agent == Agent::advisor() || *input.agent == Agent::ember() {
        return None;
    }
    let settings = settings_of(app, input.project_id).ok()?;
    if settings.mode == AdvisorMode::Off || !settings.delegation_review {
        return None;
    }
    let locale = locale_from_app(app);
    let card_ctx = input
        .item_id
        .and_then(|item| card_context(app, input.project_id, item).ok());
    let git_summary = input.working_dir.and_then(git_diff_summary);
    let prompt = delegation_review_prompt(
        locale,
        input.requester_name,
        input.agent_name,
        input.request,
        input.delivery,
        card_ctx.as_deref(),
        input.activity_summary,
        git_summary.as_deref(),
        input.round,
        input.max_rounds,
        input.previous_feedback,
    );
    let raw = match consult(
        app,
        input.project_id,
        input.item_id,
        "delegation_review",
        settings.consult_tier,
        &prompt,
    )
    .await
    {
        Ok(text) => text,
        Err(error) => {
            let msg = i18n::format(
                locale,
                "orchestrator.advisor.notes.delegationReviewFailed",
                &[("agent", input.agent_name), ("error", &error)],
            );
            note_scoped(app, input.project_id, input.channel_id, input.item_id, &msg);
            return None;
        }
    };
    let parsed = parse_delegation_review(&raw)?;
    match parsed.verdict {
        DelegationVerdict::Approve => {
            let summary = if parsed.summary.is_empty() {
                i18n::text(locale, "orchestrator.advisor.notes.approvedDefault").to_string()
            } else {
                parsed.summary.clone()
            };
            let msg = i18n::format(
                locale,
                "orchestrator.advisor.notes.delegationApproved",
                &[
                    ("agent", input.agent_name),
                    ("requester", input.requester_name),
                    ("summary", &summary),
                ],
            );
            note_scoped(app, input.project_id, input.channel_id, input.item_id, &msg);
            Some(DelegationReviewOutcome::Approved { summary })
        }
        DelegationVerdict::NeedsFix => {
            let feedback = parsed.formatted_feedback(locale);
            let summary = if parsed.summary.is_empty() {
                feedback.lines().next().unwrap_or_default().to_string()
            } else {
                parsed.summary.clone()
            };
            let msg = i18n::format(
                locale,
                "orchestrator.advisor.notes.delegationNeedsFix",
                &[
                    ("agent", input.agent_name),
                    ("round", &input.round.to_string()),
                    ("maxRounds", &input.max_rounds.to_string()),
                    ("summary", &summary),
                ],
            );
            note_scoped(app, input.project_id, input.channel_id, input.item_id, &msg);
            if let Some(item_id) = input.item_id {
                if let Some(db) = app.state::<DbState>().db() {
                    let _ = db.add_card_activity(input.project_id, item_id, &msg);
                }
            }
            Some(DelegationReviewOutcome::NeedsFix { summary, feedback })
        }
    }
}

pub(crate) fn build_revision_prompt(
    locale: Locale,
    requester_name: &str,
    feedback: &str,
    round: u32,
    max_rounds: u32,
) -> String {
    i18n::format(
        locale,
        "orchestrator.advisor.prompts.revisionForAgent",
        &[
            ("requester", requester_name),
            ("feedback", feedback),
            ("round", &round.to_string()),
            ("maxRounds", &max_rounds.to_string()),
        ],
    )
}

// Revisão antes de fechar o card: Some(motivo) quando o Advisor pede ajuste. Falha do Advisor nunca barra a entrega.
pub(crate) async fn review_delivery(app: &AppHandle, project_id: i64, item_id: &str) -> Option<String> {
    let settings = settings_of(app, project_id).ok()?;
    if settings.mode == AdvisorMode::Off || !settings.review {
        return None;
    }
    let locale = locale_from_app(app);
    let mut context = card_context(app, project_id, item_id).ok()?;
    if let Some(diff) = load_project(app, project_id)
        .ok()
        .and_then(|project| project_dir_of(&project).ok())
        .and_then(|dir| git_diff_summary(&dir))
    {
        let diff_label = i18n::text(locale, "orchestrator.advisor.context.gitChanges");
        context.push_str(&format!("\n{diff_label}:\n{diff}\n"));
    }
    let instructions = i18n::text(locale, "orchestrator.advisor.prompts.cardReview");
    let prompt = format!("{context}\n{instructions}");
    let outcome = consult(app, project_id, Some(item_id), "review", settings.consult_tier, &prompt).await;
    let raw = match outcome {
        Ok(text) => text,
        Err(error) => {
            let msg = i18n::format(
                locale,
                "orchestrator.advisor.notes.reviewFailed",
                &[("item", item_id), ("error", &error)],
            );
            note_scoped(app, project_id, None, Some(item_id), &msg);
            return None;
        }
    };
    if let Some(review) = parse_delegation_review(&raw) {
        let msg = i18n::format(
            locale,
            "orchestrator.advisor.notes.reviewDone",
            &[("item", item_id), ("summary", &review.summary)],
        );
        note_scoped(app, project_id, None, Some(item_id), &msg);
        return (review.verdict == DelegationVerdict::NeedsFix)
            .then(|| review.formatted_feedback(locale));
    }
    let advice = parse_advice(&raw, &[])?;
    let msg = i18n::format(
        locale,
        "orchestrator.advisor.notes.reviewDone",
        &[("item", item_id), ("summary", &advice.summary)],
    );
    note_scoped(app, project_id, None, Some(item_id), &msg);
    (advice.verdict != Verdict::Follow).then_some(advice.summary)
}

// QA na passagem de etapa: resumo e verificação com o contexto da delegação, solto para não prender a passagem.
pub(crate) fn qa_on_passage(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    channel_id: Option<i64>,
    from: &Agent,
    to: &Agent,
    request_context: Option<&str>,
) {
    let (app, item_id) = (app.clone(), item_id.to_string());
    let (from, to) = (from.to_string(), to.to_string());
    let request_context = request_context.map(|text| {
        let trimmed = text.trim();
        let clipped: String = trimmed.chars().take(MAX_PASSAGE_CONTEXT_CHARS).collect();
        clipped
    });
    tauri::async_runtime::spawn(async move {
        let Ok(settings) = settings_of(&app, project_id) else { return };
        if settings.mode == AdvisorMode::Off || !settings.handoff_qa {
            return;
        }
        let db_state = app.state::<DbState>();
        let Ok(db) = db_state.require() else { return };
        let Ok(card) = db.read_card(project_id, &item_id) else { return };
        if card.effort.is_some_and(|effort| effort < QA_MIN_EFFORT) {
            return;
        }
        let locale = locale_from_app(&app);
        let Ok(mut context) = card_context(&app, project_id, &item_id) else { return };
        if let Some(req) = request_context.as_deref().filter(|s| !s.is_empty()) {
            let label = i18n::text(locale, "orchestrator.advisor.context.delegationRequest");
            context.push_str(&format!("\n{label}:\n{req}\n"));
        }
        let instructions = i18n::format(
            locale,
            "orchestrator.advisor.prompts.handoffQa",
            &[("from", &from), ("to", &to)],
        );
        let prompt = format!("{context}\n{instructions}");
        match consult(&app, project_id, Some(&item_id), "review", settings.consult_tier, &prompt).await {
            Ok(text) => {
                let msg = i18n::format(
                    locale,
                    "orchestrator.advisor.notes.handoffQaDone",
                    &[("from", &from), ("to", &to), ("item", &item_id), ("summary", text.trim())],
                );
                note_scoped(&app, project_id, channel_id, Some(&item_id), &msg);
            }
            Err(error) => {
                let msg = i18n::format(
                    locale,
                    "orchestrator.advisor.notes.handoffQaFailed",
                    &[("item", &item_id), ("error", &error)],
                );
                note_scoped(&app, project_id, channel_id, Some(&item_id), &msg);
            }
        }
    });
}

// Devolução: o Advisor decide se o agente precisa de mais modelo. Automático aplica; perguntar só recomenda no feed.
pub(crate) fn reevaluate_after_return(app: &AppHandle, project_id: i64, item_id: &str, agent: &Agent, motive: &str) {
    let (app, item_id, agent, motive) = (app.clone(), item_id.to_string(), agent.clone(), motive.to_string());
    tauri::async_runtime::spawn(async move {
        let Ok(settings) = settings_of(&app, project_id) else { return };
        if settings.mode == AdvisorMode::Off || !settings.reevaluate || agent.is_outside_map() {
            return;
        }
        let locale = locale_from_app(&app);
        let Ok(context) = card_context(&app, project_id, &item_id) else { return };
        let instructions = i18n::format(
            locale,
            "orchestrator.advisor.prompts.reevaluate",
            &[("agent", agent.as_str()), ("motive", &motive)],
        );
        let prompt = format!("{context}\n{instructions}");
        let advice = match consult(&app, project_id, Some(&item_id), "review", settings.consult_tier, &prompt).await {
            Ok(text) => parse_advice(&text, &[1]),
            Err(error) => {
                let msg = i18n::format(
                    locale,
                    "orchestrator.advisor.notes.reevaluateFailed",
                    &[("item", &item_id), ("error", &error)],
                );
                note(&app, project_id, &msg);
                return;
            }
        };
        let Some(stage) = advice.as_ref().and_then(|advice| advice.stages.first()) else { return };
        let summary = advice.as_ref().map_or("", |advice| advice.summary.as_str());
        if settings.mode == AdvisorMode::Auto {
            let db_state = app.state::<DbState>();
            let Ok(db) = db_state.require() else { return };
            let step = StepOverride { tier: stage.tier, effort: stage.effort.clone(), source: OverrideSource::Advisor };
            if set_advisor_override(db, project_id, &item_id, &agent, step).unwrap_or(false) {
                let msg = i18n::format(
                    locale,
                    "orchestrator.advisor.notes.reevaluateApplied",
                    &[("agent", agent.as_str()), ("item", &item_id), ("summary", summary)],
                );
                note_scoped(&app, project_id, None, Some(&item_id), &msg);
            }
        } else {
            let wanted = describe_picks(&[StagePick {
                n: stage.n,
                agent: agent.to_string(),
                tier: stage.tier,
                effort: stage.effort.clone(),
                reason: stage.reason.clone(),
            }]);
            let msg = i18n::format(
                locale,
                "orchestrator.advisor.notes.reevaluateSuggested",
                &[
                    ("agent", agent.as_str()),
                    ("item", &item_id),
                    ("wanted", &wanted),
                    ("summary", summary),
                ],
            );
            note_scoped(&app, project_id, None, Some(&item_id), &msg);
        }
    });
}
