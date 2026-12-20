use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::db::{BacklogItem, DbState};
use crate::i18n::{self, locale_from_app};

use super::super::backlog::notify_backlog_changed;
use super::super::card_workspace::{self, CardWorkspaceInput};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PrepareItemWorkspaceArgs {
    pub project_id: i64,
    pub item_id: String,
    pub workspace: CardWorkspaceInput,
}

// Dá ao card já criado o ambiente que o diálogo de novo pedido daria; card com worktree não troca de branch.
pub(crate) async fn prepare_item_workspace_exec(
    app: &AppHandle,
    args: PrepareItemWorkspaceArgs,
) -> Result<BacklogItem, String> {
    let locale = locale_from_app(app);
    card_workspace::validate(&args.workspace, locale)?;
    {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        let card = db
            .read_card(args.project_id, &args.item_id)
            .map_err(|error| error.to_string())?;
        if card.worktree_path.is_some() {
            return Err(i18n::format(
                locale,
                "cardWorkspace.errors.alreadyHasWorkspace",
                &[("item", &args.item_id)],
            ));
        }
    }
    card_workspace::apply(app, args.project_id, &args.item_id, args.workspace).await?;
    notify_backlog_changed(app, args.project_id);
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.read_card(args.project_id, &args.item_id)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub async fn prepare_item_workspace(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    workspace: CardWorkspaceInput,
) -> Result<BacklogItem, String> {
    prepare_item_workspace_exec(
        &app,
        PrepareItemWorkspaceArgs {
            project_id,
            item_id,
            workspace,
        },
    )
    .await
}
