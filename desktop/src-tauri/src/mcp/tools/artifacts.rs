use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::commands::artifact_versions::artifact_card_marker;
use crate::commands::artifacts::notify_artifacts_changed;
use crate::commands::backlog::with_plan_agent_ids;
use crate::commands::entity_card::plan_entity_card;
use crate::db::{
    ArtifactDocumentPatch, ArtifactTab, Db, DbState, ItemPlanInput, NewArtifactDocument,
};

use super::super::registry::Binding;
use super::super::slot::SlotDecision;
use super::backlog::record_backlog_change;
use super::{
    refusal_or_system, to_json, ToolText, ARTIFACT_OPS, ARTIFACT_OP_CHECK, ARTIFACT_OP_CREATE,
    ARTIFACT_OP_LIST, ARTIFACT_OP_READ, ARTIFACT_OP_UPDATE, CRITERION_DONE, CRITERION_UNDONE,
};
use crate::i18n::{self, locale_from_app};

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct SavePlanArgs {
    item_id: String,
    #[serde(flatten)]
    plan: ItemPlanInput,
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct CriterionArgs {
    artifact_id: String,
    criterion_id: String,
    #[serde(default)]
    done: Option<bool>,
    #[serde(default)]
    blocked: Option<bool>,
    #[serde(default)]
    blocked_reason: Option<String>,
}
pub(super) fn save_item_plan(app: &AppHandle, binding: &Binding, args: SavePlanArgs) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let requested_state = args.plan.state.clone();
    let plan = {
        let state = app.state::<DbState>();
        let db = state
            .require()
            .map_err(|error| refusal_or_system(locale, &error))?;
        let plan = db
            .agent_plan(binding.project_id, &args.item_id, with_plan_agent_ids(app, args.plan))
            .map_err(|error| refusal_or_system(locale, &error))?;
        match db.save_item_plan(binding.project_id, &args.item_id, &plan) {
            Ok(true) => crate::orchestrator::advisor::on_plan_approved(
                app,
                binding.project_id,
                &args.item_id,
            ),
            Ok(false) => {}
            Err(error) => return Err(refusal_or_system(locale, &error)),
        }
        crate::commands::learning::prepopulate_card_graph_from_plan(
            db,
            binding.project_id,
            &args.item_id,
            binding.agent.as_str(),
            &plan,
        );
        plan
    };
    let awaits_user = plan.state != requested_state && plan.is_proposed();
    let message_key = if awaits_user { "mcpBacklog.planAwaitsUser" } else { "mcpBacklog.planSaved" };
    let message = i18n::format(locale, message_key, &[("id", &args.item_id)]);
    let card_marker = plan_entity_card(
        &args.item_id,
        &plan.state,
        plan.proposal.as_deref().unwrap_or_default(),
    );
    record_backlog_change(app, binding, vec![message.clone(), card_marker]);
    Ok(message)
}

pub(super) fn set_artifact_criterion(
    app: &AppHandle,
    binding: &Binding,
    args: CriterionArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    if args.blocked == Some(true) {
        let reason = args
            .blocked_reason
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let (stage, criterion_text) = db
            .set_artifact_criterion_blocked(
                binding.project_id,
                &args.artifact_id,
                &args.criterion_id,
                true,
                reason,
            )
            .map_err(|error| refusal_or_system(locale, &error))?;
        let reason_label =
            reason.unwrap_or_else(|| i18n::text(locale, "mcpArtifacts.blockedReasonDefault"));
        let message = format!(
            "Critério {} do plano {} marcado como bloqueado: {}.",
            args.criterion_id, args.artifact_id, reason_label
        );
        record_backlog_change(app, binding, vec![message.clone()]);
        if let Some(stage_id) = stage {
            let _ =
                crate::orchestrator::publish_plan_stage_change(app, binding.project_id, &stage_id);
        }
        let mut slot = binding.slot.lock();
        if slot.decision.is_none() {
            let title = i18n::format(
                locale,
                "mcpArtifacts.blockedTitle",
                &[("id", &args.criterion_id)],
            );
            let detail = format!("{criterion_text}\n\n{reason_label}");
            let options = [
                i18n::text(locale, "mcpArtifacts.blockedOptions.unblock"),
                i18n::text(locale, "mcpArtifacts.blockedOptions.skip"),
                i18n::text(locale, "mcpArtifacts.blockedOptions.stop"),
            ];
            if let Ok(decision) = SlotDecision::validated("escolha", &title, &detail, options) {
                slot.decision = Some(decision);
            }
        }
        return Ok(message);
    }

    if args.blocked == Some(false) && args.done.is_none() {
        let (stage, _) = db
            .set_artifact_criterion_blocked(
                binding.project_id,
                &args.artifact_id,
                &args.criterion_id,
                false,
                None,
            )
            .map_err(|error| refusal_or_system(locale, &error))?;
        let message = format!(
            "Critério {} do plano {} desbloqueado.",
            args.criterion_id, args.artifact_id
        );
        record_backlog_change(app, binding, vec![message.clone()]);
        if let Some(stage_id) = stage {
            let _ =
                crate::orchestrator::publish_plan_stage_change(app, binding.project_id, &stage_id);
        }
        return Ok(message);
    }

    let Some(done) = args.done else {
        return Err(i18n::format(
            locale,
            "mcpResults.invalidArguments",
            &[
                ("tool", "artifact_set_criterion"),
                ("error", "missing field `done`"),
            ],
        ));
    };
    let stage = db
        .set_artifact_criterion(
            binding.project_id,
            &args.artifact_id,
            &args.criterion_id,
            done,
        )
        .map_err(|error| refusal_or_system(locale, &error))?;
    let mark = if done {
        CRITERION_DONE.get(locale)
    } else {
        CRITERION_UNDONE.get(locale)
    };
    let message = format!(
        "Critério {} do plano {} {mark}.",
        args.criterion_id, args.artifact_id
    );
    record_backlog_change(app, binding, vec![message.clone()]);
    if let Some(stage_id) = stage {
        // O banco já gravou: falha ao avisar a tela não vira erro para o agente.
        let _ = crate::orchestrator::publish_plan_stage_change(app, binding.project_id, &stage_id);
    }
    Ok(message)
}

#[derive(Deserialize)]
#[cfg_attr(test, derive(Debug))]
pub(super) struct ArtifactArgs {
    op: String,
    id: Option<String>,
    kind: Option<String>,
    title: Option<String>,
    summary: Option<String>,
    body: Option<String>,
    file_path: Option<String>,
    tags: Option<Vec<String>>,
    tabs: Option<Vec<ArtifactTab>>,
    #[serde(alias = "groupId")]
    group_id: Option<String>,
    index: Option<usize>,
    done: Option<bool>,
    expected_updated_at: Option<i64>,
}

fn missing_artifact_field(op: &str, field: &str) -> String {
    format!("A operação '{op}' de artefato exige o campo '{field}'.")
}

fn resolve_artifact_file_path(db: &Db, project_id: i64, raw: Option<String>) -> Option<String> {
    let trimmed = raw?.trim().to_string();
    if trimmed.is_empty() {
        return Some(String::new());
    }
    let candidate = std::path::Path::new(&trimmed);
    if candidate.is_absolute() {
        return Some(trimmed);
    }
    if let Ok(project) = db.project(project_id) {
        let base = project.path.trim();
        if !base.is_empty() {
            return Some(
                std::path::Path::new(base)
                    .join(candidate)
                    .to_string_lossy()
                    .into_owned(),
            );
        }
    }
    Some(trimmed)
}

// Artefato criado ou alterado durante a execução de um card entra na conversa e na galeria daquele card.
fn link_to_running_card(app: &AppHandle, db: &Db, binding: &Binding, artifact_id: &str) {
    let project_id = binding.project_id;
    let Some(item_id) =
        crate::orchestrator::task_card::running_root_item(app, project_id, &binding.agent)
    else {
        return;
    };
    let execution_id = db
        .current_execution(project_id, &item_id)
        .ok()
        .flatten()
        .map(|execution| execution.id);
    if db
        .link_artifact_document(project_id, artifact_id, &item_id, execution_id)
        .unwrap_or(false)
    {
        crate::orchestrator::task_card::schedule_publish(app, project_id, &item_id);
    }
}

pub(super) fn artifact(app: &AppHandle, binding: &Binding, args: ArtifactArgs) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    let project_id = binding.project_id;
    let op = args.op.as_str();
    let id = || {
        args.id
            .clone()
            .ok_or_else(|| missing_artifact_field(op, "id"))
    };
    match op {
        ARTIFACT_OP_LIST => to_json(
            locale,
            &db.list_artifact_summaries(project_id)
                .map_err(|error| refusal_or_system(locale, &error))?,
        ),
        ARTIFACT_OP_READ => to_json(
            locale,
            &db.get_artifact(project_id, &id()?)
                .map_err(|error| refusal_or_system(locale, &error))?,
        ),
        ARTIFACT_OP_CREATE => {
            let kind = args
                .kind
                .clone()
                .ok_or_else(|| missing_artifact_field(op, "kind"))?;
            let title = args
                .title
                .clone()
                .ok_or_else(|| missing_artifact_field(op, "title"))?;
            let file_path = resolve_artifact_file_path(db, project_id, args.file_path);
            let document = db
                .create_artifact_document(
                    project_id,
                    NewArtifactDocument {
                        kind,
                        title,
                        summary: args.summary,
                        body: args.body,
                        file_path,
                        tags: args.tags.unwrap_or_default(),
                        tabs: args.tabs,
                        author: Some(binding.agent.as_str().to_string()),
                        group_id: args.group_id,
                        ..NewArtifactDocument::default()
                    },
                )
                .map_err(|error| refusal_or_system(locale, &error))?;
            link_to_running_card(app, db, binding, &document.id);
            binding
                .slot
                .lock()
                .confirmations
                .push(artifact_card_marker(&document));
            notify_artifacts_changed(app, project_id);
            to_json(locale, &document)
        }
        ARTIFACT_OP_UPDATE => {
            let file_path = resolve_artifact_file_path(db, project_id, args.file_path);
            let document = db
                .update_artifact_document(
                    project_id,
                    &id()?,
                    ArtifactDocumentPatch {
                        title: args.title,
                        summary: args.summary,
                        body: args.body,
                        file_path,
                        tags: args.tags,
                        tabs: args.tabs,
                        group_id: args.group_id,
                        expected_updated_at: args.expected_updated_at,
                    },
                )
                .map_err(|error| refusal_or_system(locale, &error))?;
            link_to_running_card(app, db, binding, &document.id);
            notify_artifacts_changed(app, project_id);
            to_json(locale, &document)
        }
        ARTIFACT_OP_CHECK => {
            let index = args
                .index
                .ok_or_else(|| missing_artifact_field(op, "index"))?;
            let done = args
                .done
                .ok_or_else(|| missing_artifact_field(op, "done"))?;
            let document = db
                .set_artifact_check(project_id, &id()?, index, done)
                .map_err(|error| refusal_or_system(locale, &error))?;
            notify_artifacts_changed(app, project_id);
            to_json(locale, &document)
        }
        other => Err(format!(
            "Operação de artefato desconhecida: {other}. Use {}.",
            ARTIFACT_OPS.join(", ")
        )),
    }
}
