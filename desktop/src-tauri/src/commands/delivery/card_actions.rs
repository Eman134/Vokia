use serde::Deserialize;
use tauri::AppHandle;

use crate::commands::blocking::run_blocking;
use crate::orchestrator::pr_watch::{self, CardGitStatus, PrStatusReport};
use crate::orchestrator::verification_gate::{self, GateReport};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CardIdActionArgs {
    pub project_id: i64,
    pub item_id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RunProjectChecksArgs {
    pub project_id: i64,
    #[serde(default)]
    pub card_id: Option<String>,
}

pub(crate) fn run_project_checks_exec(
    app: &AppHandle,
    args: RunProjectChecksArgs,
) -> Result<GateReport, String> {
    verification_gate::run_for_project_blocking(app, args.project_id, args.card_id.as_deref())
}

pub(crate) fn open_card_pr_exec(
    app: &AppHandle,
    args: CardIdActionArgs,
) -> Result<PrStatusReport, String> {
    pr_watch::open_card_pr(app, args.project_id, &args.item_id)
}

pub(crate) fn check_card_pr_exec(
    app: &AppHandle,
    args: CardIdActionArgs,
) -> Result<PrStatusReport, String> {
    pr_watch::check_card_pr(app, args.project_id, &args.item_id)
}

pub(crate) fn get_card_git_status_exec(
    app: &AppHandle,
    args: CardIdActionArgs,
) -> Result<CardGitStatus, String> {
    pr_watch::card_git_status(app, args.project_id, &args.item_id)
}

#[tauri::command]
pub async fn open_card_pr(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<PrStatusReport, String> {
    let worker = app.clone();
    run_blocking(&app, "commandsExt.delivery.openPrFailed", move || {
        open_card_pr_exec(
            &worker,
            CardIdActionArgs {
                project_id,
                item_id,
            },
        )
    })
    .await
}

#[tauri::command]
pub async fn check_card_pr(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<PrStatusReport, String> {
    let worker = app.clone();
    run_blocking(&app, "commandsExt.delivery.checkPrFailed", move || {
        check_card_pr_exec(
            &worker,
            CardIdActionArgs {
                project_id,
                item_id,
            },
        )
    })
    .await
}

#[tauri::command]
pub async fn get_card_git_status(
    app: AppHandle,
    project_id: i64,
    item_id: String,
) -> Result<CardGitStatus, String> {
    let worker = app.clone();
    run_blocking(
        &app,
        "commandsExt.delivery.cardGitStatusFailed",
        move || {
            get_card_git_status_exec(
                &worker,
                CardIdActionArgs {
                    project_id,
                    item_id,
                },
            )
        },
    )
    .await
}

#[tauri::command]
pub async fn run_project_checks(
    app: AppHandle,
    project_id: i64,
    card_id: Option<String>,
) -> Result<GateReport, String> {
    verification_gate::run_for_project(&app, project_id, card_id.as_deref()).await
}
