use super::super::super::registry::Binding;
use super::super::refusal_or_system;
use super::super::ToolText;
use super::args::{MoveArgs, SubmitForReviewArgs};
use super::ops::record_backlog_change;
use super::texts::{format, text};
use crate::db::AgentActor;
use crate::db::CardOperation;
use crate::db::CardOutcome;
use crate::db::DbState;
use crate::i18n::locale_from_app;
use tauri::AppHandle;
use tauri::Manager;

pub(in crate::mcp::tools) fn submit_for_review(
    app: &AppHandle,
    binding: &Binding,
    args: SubmitForReviewArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    let slot_item_id = binding.slot.lock().item_id.clone();
    let item_id = args
        .item_id
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or(slot_item_id)
        .ok_or_else(|| text(locale, "itemIdRequired"))?;
    let note = args.note.as_deref().unwrap_or("").trim();
    crate::orchestrator::validation::submit_card_for_review(
        app,
        &app.state::<crate::state::AppState>(),
        binding.project_id,
        &item_id,
        &binding.agent,
        note,
    )
    .map_err(|error| error.to_string())?;
    Ok(format(locale, "submittedForReview", &[("id", &item_id)]))
}

pub(in crate::mcp::tools) fn move_card(
    app: &AppHandle,
    binding: &Binding,
    args: MoveArgs,
) -> ToolText {
    apply(
        app,
        binding,
        CardOperation::Move {
            id: args.id,
            column: args.column,
        },
    )
}

pub(super) fn apply(app: &AppHandle, binding: &Binding, operation: CardOperation) -> ToolText {
    let locale = locale_from_app(app);
    let (current_card, user_request) = {
        let slot = binding.slot.lock();
        (slot.item_id.clone(), slot.user_request.clone())
    };
    let actor = AgentActor {
        id: binding.agent.clone(),
        name: binding.agent_name.clone(),
        current_card,
        user_request,
    };
    let is_update = matches!(operation, CardOperation::Update { .. });
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    let results = db
        .apply_card_operations(binding.project_id, &actor, &[operation])
        .map_err(|error| refusal_or_system(locale, &error))?;
    let mut messages = Vec::new();
    let mut card_markers = Vec::new();
    let mut changed = false;
    for card in results {
        match card.outcome {
            CardOutcome::Created => {
                changed = true;
                messages.push(format(
                    locale,
                    "cardCreated",
                    &[("id", &card.id), ("title", &card.title)],
                ));
                card_markers.push(crate::commands::entity_card::backlog_entity_card(
                    &card.id,
                    &card.title,
                    &card.column,
                ));
            }
            CardOutcome::Updated => {
                changed = true;
                messages.push(format(
                    locale,
                    "cardUpdated",
                    &[("id", &card.id), ("title", &card.title)],
                ));
            }
            CardOutcome::Moved => {
                changed = true;
                messages.push(format(
                    locale,
                    "cardMoved",
                    &[("id", &card.id), ("column", &card.column)],
                ));
            }
            CardOutcome::Unchanged if is_update => {
                messages.push(format(locale, "cardUnchangedUpdate", &[("id", &card.id)]));
            }
            CardOutcome::Unchanged => {
                messages.push(format(
                    locale,
                    "cardUnchangedColumn",
                    &[("id", &card.id), ("column", &card.column)],
                ));
            }
        }
    }
    let text = messages.join("\n");
    if changed {
        messages.extend(card_markers);
        record_backlog_change(app, binding, messages);
    }
    Ok(text)
}
