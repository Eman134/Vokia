use super::super::super::registry::Binding;
use super::super::refusal_or_system;
use super::super::ToolText;
use super::super::SYSTEM_FAILURE;
use super::args::{ItemArgs, LabelArgs, ResponsibleArgs};
use super::texts::format;
use crate::agents::AgentRegistry;
use crate::db::Db;
use crate::db::DbError;
use crate::db::DbState;
use crate::i18n::locale_from_app;
use crate::orchestrator::{command_consent, emit_backlog_changed};
use serde_json::json;
use tauri::AppHandle;
use tauri::Manager;

const DELETE_ITEM_COMMAND: &str = "delete_backlog_item";

pub(super) fn run_backlog_op(
    app: &AppHandle,
    binding: &Binding,
    op: impl FnOnce(&Db) -> Result<String, DbError>,
) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    let message = op(&db).map_err(|error| refusal_or_system(locale, &error))?;
    record_backlog_change(app, binding, vec![message.clone()]);
    Ok(message)
}

pub(in crate::mcp::tools) fn add_backlog_label(
    app: &AppHandle,
    binding: &Binding,
    args: LabelArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    run_backlog_op(app, binding, |db| {
        db.add_backlog_label(binding.project_id, &args.item_id, &args.label)?;
        Ok(format(
            locale,
            "labelAdded",
            &[("label", args.label.trim()), ("id", &args.item_id)],
        ))
    })
}

pub(in crate::mcp::tools) fn remove_backlog_label(
    app: &AppHandle,
    binding: &Binding,
    args: LabelArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    run_backlog_op(app, binding, |db| {
        db.remove_backlog_label(binding.project_id, &args.item_id, &args.label)?;
        Ok(format(
            locale,
            "labelRemoved",
            &[("label", args.label.trim()), ("id", &args.item_id)],
        ))
    })
}

pub(in crate::mcp::tools) fn set_backlog_responsible(
    app: &AppHandle,
    binding: &Binding,
    args: ResponsibleArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    let name = args.agent.trim();
    let agent = team
        .named(name)
        .ok_or_else(|| DbError::ResponsibleOutsideTeam(name.to_string()).to_string())?;
    run_backlog_op(app, binding, |db| {
        db.set_backlog_responsible(
            binding.project_id,
            &args.item_id,
            &agent,
            &team,
            Some(&binding.agent),
        )?;
        if let Some(ref code) = args.public_id {
            db.set_backlog_public_id(binding.project_id, &args.item_id, code)?;
        }
        if let Some(ref style) = args.execution_style {
            db.set_item_execution_style(binding.project_id, &args.item_id, Some(style.as_str()))?;
        }
        Ok(format(
            locale,
            "responsibleSet",
            &[
                ("id", &args.item_id),
                ("name", &team.name_of(&agent).to_string()),
            ],
        ))
    })
}

pub(in crate::mcp::tools) fn archive_backlog_item(
    app: &AppHandle,
    binding: &Binding,
    args: ItemArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    run_backlog_op(app, binding, |db| {
        db.archive_backlog_item(binding.project_id, &args.item_id)?;
        Ok(format(locale, "archived", &[("id", &args.item_id)]))
    })
}

pub(in crate::mcp::tools) fn restore_backlog_item(
    app: &AppHandle,
    binding: &Binding,
    args: ItemArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    run_backlog_op(app, binding, |db| {
        db.restore_backlog_item(binding.project_id, &args.item_id)?;
        Ok(format(locale, "restored", &[("id", &args.item_id)]))
    })
}

pub(in crate::mcp::tools) fn delete_backlog_item(
    app: &AppHandle,
    binding: &Binding,
    args: ItemArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    app.state::<DbState>()
        .require()
        .and_then(|db| db.read_card(binding.project_id, &args.item_id))
        .map_err(|error| refusal_or_system(locale, &error))?;
    let arguments = json!({ "projectId": binding.project_id, "itemId": args.item_id });
    let origin_item = binding.slot.lock().item_id.clone();
    if let Some(pending) = command_consent::pending_confirmation(
        app,
        &binding.agent,
        binding.project_id,
        origin_item.as_deref(),
        DELETE_ITEM_COMMAND,
        &arguments,
    ) {
        return pending.map(|awaiting| awaiting.to_string());
    }
    run_backlog_op(app, binding, |db| {
        db.delete_backlog_item(binding.project_id, &args.item_id)?;
        Ok(format(locale, "deleted", &[("id", &args.item_id)]))
    })
}

pub(in crate::mcp::tools) fn record_backlog_change(
    app: &AppHandle,
    binding: &Binding,
    messages: Vec<String>,
) {
    {
        let mut slot = binding.slot.lock();
        slot.confirmations.extend(messages);
        slot.changed = true;
    }
    // O banco já gravou; falha ao avisar o front não pode virar erro para o agente, que repetiria a escrita.
    let _ = emit_backlog_changed(app, binding.project_id);
}
