use tauri::{AppHandle, Emitter, Manager, State};

use crate::agents::AgentRegistry;
use crate::db::{Db, DbState, ImportPreview, ImportResult, ProjectCatalogSummary};
use crate::events::{VokiaEvent, EVENT_NAME};

#[tauri::command]
pub fn list_projects_catalog_summary(
    db: State<'_, DbState>,
) -> Result<Vec<ProjectCatalogSummary>, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.list_projects_catalog_summary()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_role_bundle(
    db: State<'_, DbState>,
    project_id: i64,
    role_id: String,
) -> Result<String, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.export_role_bundle(project_id, &role_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_agent_bundle(
    db: State<'_, DbState>,
    project_id: i64,
    agent_id: String,
) -> Result<String, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.export_agent_bundle(project_id, &agent_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn export_flow_bundle(
    db: State<'_, DbState>,
    project_id: i64,
    flow_id: String,
) -> Result<String, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.export_flow_bundle(project_id, &flow_id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn preview_import_bundle(
    db: State<'_, DbState>,
    target_project_id: i64,
    json: String,
) -> Result<ImportPreview, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    db.preview_import_bundle(target_project_id, &json)
        .map_err(|e| e.to_string())
}

fn adopt_agents(app: &AppHandle, db: &Db, project_id: i64, result: &ImportResult) -> Result<(), String> {
    let mut agents = db.list_project_agents(project_id).map_err(|e| e.to_string())?;
    agents.retain(|agent| result.agent_ids.iter().any(|id| id == agent.id.as_str()));
    app.state::<AgentRegistry>().adopt(agents).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn apply_import_bundle(
    app: AppHandle,
    db: State<'_, DbState>,
    target_project_id: i64,
    json: String,
    strategy: String,
) -> Result<ImportResult, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    let result = db
        .apply_import_bundle(target_project_id, &json, &strategy)
        .map_err(|e| e.to_string())?;
    adopt_agents(&app, db, target_project_id, &result)?;
    let _ = app.emit(EVENT_NAME, VokiaEvent::OrchestrationChanged);
    Ok(result)
}

#[tauri::command]
pub fn clone_from_project(
    app: AppHandle,
    db: State<'_, DbState>,
    source_project_id: i64,
    target_project_id: i64,
    kind: String,
    ids: Vec<String>,
) -> Result<ImportResult, String> {
    let db = db.require().map_err(|e| e.to_string())?;
    let result = db
        .clone_from_project(source_project_id, target_project_id, &kind, &ids)
        .map_err(|e| e.to_string())?;
    adopt_agents(&app, db, target_project_id, &result)?;
    let _ = app.emit(EVENT_NAME, VokiaEvent::OrchestrationChanged);
    Ok(result)
}
