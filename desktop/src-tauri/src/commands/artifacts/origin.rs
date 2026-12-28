use tauri::AppHandle;

use crate::db::{ArtifactDocument, Db};
use crate::events::Agent;
use crate::orchestrator::task_card;

// Artefato criado ou alterado durante a execução de um card entra na conversa e na galeria daquele card.
// Sessão de thread avulsa não executa card: o que o mesmo agente roda em paralelo não é a origem dela.
pub(crate) fn link_to_running_card(
    app: &AppHandle,
    db: &Db,
    agent: &Agent,
    room_id: Option<&str>,
    project_id: i64,
    document: &mut ArtifactDocument,
) {
    if room_id.is_some() {
        return;
    }
    let Some(item_id) = task_card::running_root_item(app, project_id, agent) else {
        return;
    };
    let execution_id = db
        .current_execution(project_id, &item_id)
        .ok()
        .flatten()
        .map(|execution| execution.id);
    if db
        .link_artifact_document(project_id, &document.id, &item_id, execution_id)
        .unwrap_or(false)
    {
        task_card::schedule_publish(app, project_id, &item_id);
        document.item_id = Some(item_id);
    }
}
