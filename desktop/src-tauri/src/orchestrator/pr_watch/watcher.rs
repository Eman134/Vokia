use std::time::Duration;

use tauri::{AppHandle, Manager};

use super::check_pr::refresh_card_pr;
use super::gh::check_gh_ready;
use crate::db::DbState;
use crate::diagnostics::{guard_step, log_warn};
use crate::i18n::locale_from_app;

const PR_POLL_INTERVAL: Duration = Duration::from_secs(60);

fn poll_open_prs(app: &AppHandle) {
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else { return };
    let linked_cards = match db.cards_with_linked_pr() {
        Ok(cards) if cards.is_empty() => return,
        Ok(cards) => cards,
        Err(error) => {
            log_warn!("[pr_watch] cards com PR não lidos: {error}");
            return;
        }
    };
    // Instalação e login valem para a máquina: uma checagem por rodada, não uma por card.
    let (gh_ok, auth_ok, _) = check_gh_ready(locale_from_app(app), &std::env::temp_dir());
    if !gh_ok || !auth_ok {
        return;
    }
    for (project_id, item_id) in linked_cards {
        if let Err(error) = refresh_card_pr(app, project_id, &item_id) {
            log_warn!("[pr_watch] PR de {item_id} não consultado: {error}");
        }
    }
}

pub fn spawn_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut interval = tokio::time::interval(PR_POLL_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            interval.tick().await;
            let poller = app.clone();
            let _ = tokio::task::spawn_blocking(move || guard_step("pr_watch", || poll_open_prs(&poller))).await;
        }
    });
}
