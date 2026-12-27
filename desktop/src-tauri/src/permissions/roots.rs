use tauri::{AppHandle, Manager};

use crate::agents::AgentRegistry;
use crate::commands::prototype::inspections_dir;
use crate::db::DbState;
use crate::events::Agent;
use crate::orchestrator::base_agent;
use crate::projects::worktree::project_worktrees_dir;

// Pasta do projeto, usada para saber se o pedido fica dentro dela. Falha de leitura vira None (pergunta).
pub(super) fn project_root(app: &AppHandle, project_id: i64) -> Option<String> {
    let db_state = app.state::<DbState>();
    db_state
        .db()
        .and_then(|db| db.project(project_id).ok())
        .map(|project| project.path)
}

// Os agentes com card trabalham em worktrees dentro dos dados do app, fora da pasta do projeto. Sem a pasta, não há escopo.
pub(super) fn worktrees_root(app: &AppHandle, project_id: i64) -> Option<String> {
    let data_dir = app.path().app_data_dir().ok()?;
    Some(project_worktrees_dir(&data_dir, project_id).to_string_lossy().into_owned())
}

// Pastas que o usuário já liberou no cadastro do agente.
pub(super) fn agent_extra_dirs(app: &AppHandle, agent: &Agent) -> Vec<String> {
    app.try_state::<AgentRegistry>()
        .and_then(|registry| registry.team().ok())
        .and_then(|team| team.profile(&base_agent(agent)).map(|profile| profile.extra_dirs.clone()))
        .unwrap_or_default()
}

// Pastas de artefatos/protótipos do projeto, capturas das inspeções e pasta temporária do Vokia.
pub(super) fn prototype_always_roots(app: &AppHandle, project_id: i64, project_dir: Option<&str>) -> Vec<String> {
    let mut roots = Vec::new();
    if let Ok(data_dir) = app.path().app_data_dir() {
        if project_id > 0 {
            roots.push(
                data_dir
                    .join("artifacts")
                    .join(project_id.to_string())
                    .to_string_lossy()
                    .into_owned(),
            );
        }
        roots.push(data_dir.join("temp").to_string_lossy().into_owned());
    }
    roots.extend(inspections_dir(app).map(|dir| dir.to_string_lossy().into_owned()));
    if let Some(project) = project_dir {
        roots.push(
            std::path::Path::new(project)
                .join("prototypes")
                .to_string_lossy()
                .into_owned(),
        );
    }
    roots
}

pub(super) fn prototype_temp_roots() -> Vec<String> {
    vec![std::env::temp_dir().to_string_lossy().into_owned()]
}

// Detecta se a thread do card atual é vinculada a um artefato de protótipo (`artifact://...` ou `item_artifacts`).
pub(super) fn is_prototype_thread(app: &AppHandle, project_id: i64, item_id: Option<&str>) -> bool {
    let Some(item_id) = item_id.filter(|id| !id.trim().is_empty()) else {
        return false;
    };
    if project_id <= 0 {
        return false;
    }
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return false;
    };
    if db
        .item_artifacts(project_id, item_id, None)
        .is_ok_and(|list| list.iter().any(|art| art.kind == crate::db::KIND_PROTOTYPE))
    {
        return true;
    }
    let Ok(Some(item)) = db.active_card(project_id, item_id) else {
        return false;
    };
    let mut doc_ids: Vec<String> = item
        .links
        .iter()
        .filter_map(|link| link.url.as_deref()?.strip_prefix("artifact://"))
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if let Some(description) = item.description.as_deref() {
        for part in description.split("artifact://").skip(1) {
            let id: String = part
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                .collect();
            if !id.is_empty() && !doc_ids.contains(&id) {
                doc_ids.push(id);
            }
        }
    }
    doc_ids.iter().any(|doc_id| {
        matches!(
            db.get_artifact(project_id, doc_id),
            Ok(crate::db::ArtifactDetail::Document(doc)) if doc.kind == crate::db::KIND_PROTOTYPE
        )
    })
}
