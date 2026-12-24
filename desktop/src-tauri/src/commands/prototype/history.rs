use tauri::{AppHandle, Manager};

use crate::agents::AgentRegistry;
use crate::db::Db;
use crate::i18n::{format, locale_from_app, text};
use crate::orchestrator::now_millis;

pub(super) const USER_WRITER: &str = "user";
pub(super) const UNDO_WRITER: &str = "undo";
// Gravações seguidas do mesmo autor dentro desta janela são um turno só: um snapshot "antes" por turno.
const TURN_WINDOW_MS: i64 = 15 * 60 * 1000;

// O agente assina com o nome de exibição; o turno é encerrado e desfeito pelo id.
pub(super) fn writer_id(app: &AppHandle, writer: &str) -> String {
    app.state::<AgentRegistry>()
        .team()
        .ok()
        .and_then(|team| team.named(writer))
        .map_or_else(|| writer.to_string(), |agent| agent.as_str().to_string())
}

// O turno continua se o último snapshot é do mesmo autor e recente; qualquer outro autor no meio abre um novo.
// Snapshot que já recebeu a conversa é de um turno encerrado: a próxima gravação do agente abre outro.
fn continues_turn(db: &Db, project_id: i64, id: &str, writer: &str) -> bool {
    let Ok(now) = now_millis() else { return false };
    db.list_artifact_versions(project_id, id)
        .ok()
        .and_then(|versions| versions.into_iter().next())
        .is_some_and(|latest| {
            latest.author.as_deref() == Some(writer) && !latest.has_turn() && now as i64 - latest.created_at < TURN_WINDOW_MS
        })
}

// Guarda o estado anterior na primeira gravação de cada turno, para "desfazer o turno" voltar a ele inteiro.
pub(super) fn snapshot_before_write(app: &AppHandle, db: &Db, project_id: i64, id: &str, author: Option<&str>) {
    let locale = locale_from_app(app);
    let writer = author.unwrap_or(USER_WRITER);
    let writer_id = writer_id(app, writer);
    if continues_turn(db, project_id, id, &writer_id) {
        return;
    }
    let label = if writer == USER_WRITER {
        text(locale, "prototype.history.beforeUserEdit").to_string()
    } else {
        format(locale, "prototype.history.beforeTurn", &[("agent", writer)])
    };
    let _ = db.save_artifact_version(project_id, id, Some(&label), Some(&writer_id));
}
