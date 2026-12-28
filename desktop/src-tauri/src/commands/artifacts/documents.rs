use std::path::Path;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use super::origin::link_to_running_card;
use super::shared::{
    absolutize_in_project, notify_artifacts_changed, remove_unused_copy, ArtifactRefArgs, ListArtifactsArgs,
};
use crate::commands::blocking::run_blocking;
use crate::commands::prototype::mirror_prototype_body;
use crate::events::Agent;
use crate::permissions::ExecutionOrigin;
use crate::db::{
    ArtifactDetail, ArtifactDocument, ArtifactDocumentPatch, ArtifactKind, ArtifactSummary, Db,
    DbState, NewArtifactDocument, ARTIFACT_KINDS,
};

const PLAN_ID_PREFIX: &str = "plano-";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CreateArtifactArgs {
    pub project_id: i64,
    #[serde(flatten)]
    pub document: NewArtifactDocument,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateArtifactArgs {
    pub project_id: i64,
    pub id: String,
    #[serde(flatten)]
    pub patch: ArtifactDocumentPatch,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetArtifactCheckArgs {
    pub project_id: i64,
    pub id: String,
    pub index: usize,
    pub done: bool,
}

// Vazio limpa o vínculo; relativo vira absoluto a partir da pasta do projeto.
fn resolve_project_file_path(db: &Db, project_id: i64, raw: Option<String>) -> Option<String> {
    let trimmed = raw?.trim().to_string();
    if trimmed.is_empty() {
        return Some(String::new());
    }
    Some(
        absolutize_in_project(db, project_id, Path::new(&trimmed))
            .to_string_lossy()
            .into_owned(),
    )
}

pub(crate) fn list_artifact_kinds_exec() -> &'static [ArtifactKind] {
    ARTIFACT_KINDS
}

pub(crate) fn list_artifacts_exec(
    app: &AppHandle,
    args: ListArtifactsArgs,
) -> Result<Vec<ArtifactSummary>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_artifact_summaries(args.project_id)
        .map_err(|error| error.to_string())
}

pub(crate) fn get_artifact_exec(
    app: &AppHandle,
    args: ArtifactRefArgs,
) -> Result<ArtifactDetail, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.get_artifact(args.project_id, &args.id)
        .map_err(|error| error.to_string())
}

pub(crate) fn create_artifact_exec(
    app: &AppHandle,
    mut args: CreateArtifactArgs,
) -> Result<ArtifactDocument, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    if args.document.kind == crate::db::KIND_PROTOTYPE {
        if let Some(ref body) = args.document.body {
            crate::db::ensure_prototype_body_is_visual(body).map_err(str::to_string)?;
        }
    }
    args.document.file_path =
        resolve_project_file_path(db, args.project_id, args.document.file_path);
    let document = db
        .create_artifact_document(args.project_id, args.document)
        .map_err(|error| error.to_string())?;
    if let Some(ref file_path) = document.file_path {
        let _ = app.asset_protocol_scope().allow_file(std::path::Path::new(file_path));
    }
    notify_artifacts_changed(app, args.project_id);
    Ok(document)
}

// `create_artifact` por `commands/call`: a origem vem da sessão do agente; a interface não tem nenhuma.
pub(crate) fn create_artifact_from_session_exec(
    app: &AppHandle,
    mut args: CreateArtifactArgs,
    agent: Option<&Agent>,
    session: Option<&ExecutionOrigin>,
) -> Result<ArtifactDocument, String> {
    let room_id = session.and_then(|origin| origin.room_id.clone());
    args.document.origin_room_id = room_id.clone();
    let project_id = args.project_id;
    let mut document = create_artifact_exec(app, args)?;
    if let Some(agent) = agent {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        link_to_running_card(app, db, agent, room_id.as_deref(), project_id, &mut document);
    }
    Ok(document)
}

pub(crate) fn update_artifact_exec(
    app: &AppHandle,
    mut args: UpdateArtifactArgs,
) -> Result<ArtifactDocument, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    if let Some(ref body) = args.patch.body {
        if let Ok(crate::db::ArtifactDetail::Document(existing)) =
            db.get_artifact(args.project_id, &args.id)
        {
            if existing.kind == crate::db::KIND_PROTOTYPE {
                crate::db::ensure_prototype_body_is_visual(body).map_err(str::to_string)?;
            }
        }
    }
    args.patch.file_path = resolve_project_file_path(db, args.project_id, args.patch.file_path);
    let body_replaced = args.patch.body.is_some() && args.patch.file_path.is_none();
    let document = db
        .update_artifact_document(args.project_id, &args.id, args.patch)
        .map_err(|error| error.to_string())?;
    let document = if body_replaced { mirror_prototype_body(app, db, args.project_id, document)? } else { document };
    if let Some(ref file_path) = document.file_path {
        let _ = app.asset_protocol_scope().allow_file(std::path::Path::new(file_path));
    }
    notify_artifacts_changed(app, args.project_id);
    Ok(document)
}

pub(crate) fn delete_artifact_exec(app: &AppHandle, args: ArtifactRefArgs) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let is_plan = args.id.starts_with(PLAN_ID_PREFIX);
    let file_path = match db.get_artifact(args.project_id, &args.id) {
        Ok(ArtifactDetail::Document(document)) => document.file_path,
        _ => None,
    };
    let deleted = if is_plan {
        db.delete_plan_cascade(args.project_id, &args.id)
    } else {
        db.delete_artifact_document(args.project_id, &args.id)
    };
    deleted.map_err(|error| error.to_string())?;
    if let Some(path) = file_path {
        remove_unused_copy(app, db, args.project_id, &path);
    }
    notify_artifacts_changed(app, args.project_id);
    if is_plan {
        let _ = crate::orchestrator::emit_backlog_changed(app, args.project_id);
    }
    Ok(())
}

pub(crate) fn set_artifact_check_exec(
    app: &AppHandle,
    args: SetArtifactCheckArgs,
) -> Result<ArtifactDocument, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let document = db
        .set_artifact_check(args.project_id, &args.id, args.index, args.done)
        .map_err(|error| error.to_string())?;
    notify_artifacts_changed(app, args.project_id);
    Ok(document)
}

#[tauri::command]
pub fn list_artifact_kinds() -> &'static [ArtifactKind] {
    list_artifact_kinds_exec()
}

#[tauri::command]
pub async fn list_artifacts(
    app: AppHandle,
    project_id: i64,
) -> Result<Vec<ArtifactSummary>, String> {
    let job_app = app.clone();
    run_blocking(&app, "commandsExt.artifacts.listFailed", move || {
        list_artifacts_exec(&job_app, ListArtifactsArgs { project_id })
    })
    .await
}

#[tauri::command]
pub async fn get_artifact(
    app: AppHandle,
    project_id: i64,
    id: String,
) -> Result<ArtifactDetail, String> {
    let job_app = app.clone();
    run_blocking(&app, "commandsExt.artifacts.readFailed", move || {
        get_artifact_exec(&job_app, ArtifactRefArgs { project_id, id })
    })
    .await
}

#[tauri::command]
pub fn create_artifact(
    app: AppHandle,
    project_id: i64,
    document: NewArtifactDocument,
) -> Result<ArtifactDocument, String> {
    create_artifact_exec(
        &app,
        CreateArtifactArgs {
            project_id,
            document,
        },
    )
}

#[tauri::command]
pub fn update_artifact(
    app: AppHandle,
    project_id: i64,
    id: String,
    patch: ArtifactDocumentPatch,
) -> Result<ArtifactDocument, String> {
    update_artifact_exec(
        &app,
        UpdateArtifactArgs {
            project_id,
            id,
            patch,
        },
    )
}

#[tauri::command]
pub fn delete_artifact(app: AppHandle, project_id: i64, id: String) -> Result<(), String> {
    delete_artifact_exec(&app, ArtifactRefArgs { project_id, id })
}

#[tauri::command]
pub fn archive_artifact(
    app: AppHandle,
    project_id: i64,
    id: String,
    archived: bool,
) -> Result<(), String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.set_artifact_archived(project_id, &id, archived)
        .map_err(|error| error.to_string())?;
    notify_artifacts_changed(&app, project_id);
    Ok(())
}

#[tauri::command]
pub fn set_artifact_check(
    app: AppHandle,
    project_id: i64,
    id: String,
    index: usize,
    done: bool,
) -> Result<ArtifactDocument, String> {
    set_artifact_check_exec(
        &app,
        SetArtifactCheckArgs {
            project_id,
            id,
            index,
            done,
        },
    )
}
