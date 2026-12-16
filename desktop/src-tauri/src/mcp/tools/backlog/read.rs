use super::super::super::registry::Binding;
use super::super::refusal_or_system;
use super::super::ToolText;
use super::super::CHECKED_MARK;
use super::super::DEFAULT_COLUMN;
use super::super::EMPTY_BACKLOG;
use super::super::LIST_LIMIT;
use super::super::NO_DESCRIPTION;
use super::super::RECENT_ACTIVITY_COUNT;
use super::super::UNCHECKED_MARK;
use super::args::{ListArgs, ReadArgs};
use super::texts::{format, text};
use crate::db::artifact_id;
use crate::db::board_column;
use crate::db::plan_stage_number;
use crate::db::BacklogItem;
use crate::db::Db;
use crate::db::DbState;
use crate::i18n::{locale_from_app, Locale};
use crate::orchestrator::delegation_brief::stage_brief;
use tauri::AppHandle;
use tauri::Manager;

const USER_REQUEST_OPEN: &str = "<pedido_do_usuario>";
const USER_REQUEST_END: &str = "</pedido_do_usuario>";

pub(in crate::mcp::tools) fn list_backlog(
    app: &AppHandle,
    binding: &Binding,
    args: ListArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    let filter = args
        .column
        .as_deref()
        .map(|requested| board_column(requested).map_err(|error| error.to_string()))
        .transpose()?;
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    let snapshot = db
        .list_backlog(binding.project_id)
        .map_err(|error| refusal_or_system(locale, &error))?;
    let matching: Vec<&BacklogItem> = snapshot
        .items
        .iter()
        .filter(|item| filter.is_none_or(|column| column_of(item) == column))
        .collect();
    if matching.is_empty() {
        return Ok(EMPTY_BACKLOG.get(locale).to_string());
    }
    let skipped = matching.len().saturating_sub(LIST_LIMIT);
    let mut lines: Vec<String> = matching[skipped..]
        .iter()
        .rev()
        .map(|item| {
            let base = format!(
                "{} | {} | {} | {} | {}",
                item.id,
                item.title,
                column_of(item),
                item.who,
                item.origin
            );
            match item.closed_at {
                Some(ms) => format!("{base} | closedAt: {ms}"),
                None => base,
            }
        })
        .collect();
    if skipped > 0 {
        lines.push(format(
            locale,
            "moreCards",
            &[("skipped", &skipped.to_string())],
        ));
    }
    Ok(lines.join("\n"))
}

pub(in crate::mcp::tools) fn read_card(
    app: &AppHandle,
    binding: &Binding,
    args: ReadArgs,
) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    card_text(locale_from_app(app), db, binding.project_id, &args.id)
}

pub(crate) fn card_text(locale: Locale, db: &Db, project_id: i64, id: &str) -> ToolText {
    let card = db
        .read_card(project_id, id)
        .map_err(|error| refusal_or_system(locale, &error))?;
    let recent = card.activity.len().saturating_sub(RECENT_ACTIVITY_COUNT);
    let heading = match card.public_id.as_deref() {
        Some(pub_id) if pub_id != card.id => {
            format!("Card {} ({}): {}", pub_id, card.id, card.title)
        }
        _ => format!("Card {}: {}", card.id, card.title),
    };
    let mut lines = vec![
        heading,
        format(locale, "column", &[("value", column_of(&card))]),
        format(locale, "owner", &[("value", &card.who.to_string())]),
        format(locale, "origin", &[("value", &card.origin.to_string())]),
    ];
    if let Some(style) = card.execution_style.as_deref() {
        let label = match style {
            "solo" => text(locale, "styleSolo"),
            "team" => text(locale, "styleTeam"),
            other => other.to_string(),
        };
        lines.push(format(locale, "executionMode", &[("label", &label)]));
    }
    if let Some(closed_at) = card.closed_at {
        lines.push(format_closed_at(locale, closed_at));
    }
    if let Some(request) = user_request_of(db, project_id, &card) {
        let hint = text(locale, "userRequestHint");
        lines.push(format!(
            "{USER_REQUEST_OPEN} ({hint})
{request}
{USER_REQUEST_END}"
        ));
    }
    lines.push(format(
        locale,
        "description",
        &[(
            "value",
            card.description
                .as_deref()
                .unwrap_or_else(|| NO_DESCRIPTION.get(locale)),
        )],
    ));
    lines.extend(progress_lines(locale, db, project_id, &card)?);
    lines.extend(
        card.activity[recent..]
            .iter()
            .map(|activity| format!("- {} {}", activity.at, activity.text)),
    );
    Ok(lines.join("\n"))
}

// Etapa de plano não recebe mensagem do usuário: herda o pedido do card pai, que é o que ela entrega.
pub(super) fn user_request_of(db: &Db, project_id: i64, card: &BacklogItem) -> Option<String> {
    if let Some(request) = card
        .user_request
        .as_deref()
        .filter(|text| !text.trim().is_empty())
    {
        return Some(request.to_string());
    }
    let parent = card.parent.as_deref()?;
    db.read_card(project_id, parent)
        .ok()?
        .user_request
        .filter(|text| !text.trim().is_empty())
}

pub(super) fn format_closed_at(locale: Locale, ms: i64) -> String {
    match chrono::DateTime::from_timestamp_millis(ms) {
        Some(dt) => {
            let local = dt.with_timezone(&chrono::Local);
            format(
                locale,
                "closedAt",
                &[
                    ("date", &local.format("%d/%m/%Y, %H:%M:%S").to_string()),
                    ("ms", &ms.to_string()),
                ],
            )
        }
        None => format(locale, "closedAtUnknown", &[("ms", &ms.to_string())]),
    }
}

// Progresso por etapa: a etapa diz qual critério do plano marcar; o plano lista as etapas e os critérios marcados.
pub(super) fn progress_lines(
    locale: Locale,
    db: &Db,
    project_id: i64,
    card: &BacklogItem,
) -> Result<Vec<String>, String> {
    let mut lines = Vec::new();
    if let Some(parent) = card.parent.as_deref() {
        lines.push(format(locale, "plan", &[("parent", parent)]));
        if let Some(number) = plan_stage_number(parent, &card.id) {
            lines.push(format(
                locale,
                "stageCriterion",
                &[
                    ("plan", &artifact_id(parent)),
                    ("number", &number.to_string()),
                ],
            ));
            if let Some(lot) = db
                .plan_stage_lot(project_id, parent, card)
                .map_err(|error| refusal_or_system(locale, &error))?
            {
                lines.push(format!(
                    "{}\n{}",
                    text(locale, "stageBriefHeading"),
                    stage_brief(&lot)
                ));
            }
        }
    }
    let Some(children) = &card.children else {
        return Ok(lines);
    };
    lines.push(format(
        locale,
        "stagesDone",
        &[
            ("done", &children.done.to_string()),
            ("total", &children.total.to_string()),
        ],
    ));
    for stage in db
        .plan_stages(project_id, &card.id)
        .map_err(|error| refusal_or_system(locale, &error))?
    {
        lines.push(format!("- {}: {}", stage.id, column_of(&stage)));
    }
    for criterion in db
        .plan_criteria(project_id, &card.id)
        .map_err(|error| refusal_or_system(locale, &error))?
    {
        let mark = if criterion.done {
            CHECKED_MARK
        } else {
            UNCHECKED_MARK
        };
        lines.push(format!("- {mark} {}: {}", criterion.id, criterion.text));
    }
    Ok(lines)
}

pub(super) fn column_of(item: &BacklogItem) -> &str {
    item.column.as_deref().unwrap_or(DEFAULT_COLUMN)
}
