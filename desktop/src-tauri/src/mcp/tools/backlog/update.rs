use super::super::super::registry::Binding;
use super::super::refusal_or_system;
use super::super::to_json;
use super::super::ToolText;
use super::super::UPDATE_WITHOUT_FIELDS;
use super::args::UpdateArgs;
use super::create::ensure_title_length;
use super::moves::apply;
use super::ops::record_backlog_change;
use super::texts::format;
use crate::db::artifact_id;
use crate::db::is_stage_finished;
use crate::db::CardOperation;
use crate::i18n::locale_from_app;
use crate::orchestration::stages::STAGE_DONE;
use crate::orchestrator::publish_plan_stage_change;
use serde_json::json;
use tauri::AppHandle;
use tauri::Manager;

pub(in crate::mcp::tools) fn update_card(
    app: &AppHandle,
    binding: &Binding,
    args: UpdateArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    let has_description = args
        .description
        .as_deref()
        .is_some_and(|description| !description.trim().is_empty());
    let has_stages = !args.completed_stage_ids.is_empty();
    let has_effort = args.effort.is_some();
    let has_execution_style = args.execution_style.is_some();
    if args.title.is_none()
        && !has_description
        && !has_stages
        && !has_effort
        && !has_execution_style
    {
        return Err(UPDATE_WITHOUT_FIELDS.get(locale).to_string());
    }
    if let Some(title) = &args.title {
        ensure_title_length(locale, title)?;
    }

    let mut card_reply = None;
    if args.title.is_some() || has_description {
        card_reply = Some(apply(
            app,
            binding,
            CardOperation::Update {
                id: args.id.clone(),
                title: args.title,
                description: args.description,
            },
        )?);
    }

    if let Some(effort) = args.effort {
        let state = app.state::<crate::db::DbState>();
        let db = state.require().map_err(|e| e.to_string())?;
        db.set_item_effort(binding.project_id, &args.id, Some(effort))
            .map_err(|error| refusal_or_system(locale, &error))?;
        let msg = format(
            locale,
            "effortSet",
            &[("id", &args.id), ("effort", &effort.to_string())],
        );
        record_backlog_change(app, binding, vec![msg.clone()]);
        if card_reply.is_none() && !has_stages && !has_execution_style {
            return Ok(msg);
        }
    }

    if let Some(ref style) = args.execution_style {
        let state = app.state::<crate::db::DbState>();
        let db = state.require().map_err(|e| e.to_string())?;
        db.set_item_execution_style(binding.project_id, &args.id, Some(style.as_str()))
            .map_err(|error| refusal_or_system(locale, &error))?;
        let msg = format(locale, "styleSet", &[("id", &args.id), ("style", style)]);
        record_backlog_change(app, binding, vec![msg.clone()]);
        if card_reply.is_none() && !has_stages {
            return Ok(msg);
        }
    }

    if !has_stages {
        return Ok(card_reply.unwrap_or_default());
    }

    let state = app.state::<crate::db::DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let completed_stages: Vec<String> = args
        .completed_stage_ids
        .iter()
        .filter_map(|stage_id| normalize_stage_id(&args.id, stage_id))
        .collect();
    for stage_id in &completed_stages {
        db.set_task_stage_state(binding.project_id, stage_id, STAGE_DONE)
            .map_err(|error| refusal_or_system(locale, &error))?;
    }
    if !completed_stages.is_empty() {
        record_backlog_change(
            app,
            binding,
            vec![format(
                locale,
                "stagesCompleted",
                &[("id", &args.id), ("stages", &completed_stages.join(", "))],
            )],
        );
        for stage_id in &completed_stages {
            let _ = publish_plan_stage_change(app, binding.project_id, stage_id);
        }
    }

    let orch = db.orchestration().map_err(|e| e.to_string())?;
    let plan_stages = db
        .plan_stages(binding.project_id, &args.id)
        .unwrap_or_default();
    let next_stage = if !plan_stages.is_empty() {
        plan_stages
            .iter()
            .find(|stage| !stage.column.as_deref().is_some_and(is_stage_finished))
            .map(|stage| {
                let orch_stage = orch
                    .task_stages
                    .iter()
                    .find(|s| s.project_id == binding.project_id && s.item_id == stage.id);
                json!({
                    "stageId": stage.id,
                    "agent": orch_stage.map_or(stage.who.as_str(), |s| s.agent.as_str()),
                    "layerId": orch_stage.and_then(|s| s.layer_id.as_deref()),
                    "state": orch_stage.map_or("pendente", |s| s.state.as_str()),
                })
            })
    } else {
        let plan_prefix = format!("{}.", artifact_id(&args.id));
        let raw_prefix = format!("{}.", args.id);
        orch.task_stages
            .iter()
            .find(|s| {
                s.project_id == binding.project_id
                    && (s.item_id.starts_with(&plan_prefix) || s.item_id.starts_with(&raw_prefix))
                    && s.state != "concluida"
            })
            .map(|s| {
                json!({
                    "stageId": s.item_id,
                    "agent": s.agent,
                    "layerId": s.layer_id,
                    "state": s.state,
                })
            })
    };

    to_json(
        locale,
        &json!({
            "itemId": args.id,
            "completedStages": completed_stages,
            "nextStage": next_stage,
        }),
    )
}

pub(super) fn normalize_stage_id(item_id: &str, raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("plano-") {
        return Some(trimmed.to_string());
    }
    if trimmed.starts_with(&format!("{item_id}.")) {
        return Some(format!("plano-{trimmed}"));
    }
    let lot_str = trimmed.strip_prefix('c').unwrap_or(trimmed);
    if let Ok(number) = lot_str.parse::<u32>() {
        return Some(format!("{}.{number}", artifact_id(item_id)));
    }
    Some(trimmed.to_string())
}
