use std::fs;
use std::path::Path;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::attachments::Attachment;
use crate::db::{ArtifactDocument, ArtifactVersion, Db, DbState, NewArtifactDocument};
use crate::i18n::{self, locale_from_app};

use super::artifacts::notify_artifacts_changed;
use super::prototype::mirror_prototype_body;
use super::entity_card::artifact_entity_card;

const TEXT_ATTACHMENT_MAX_BYTES: u64 = 64 * 1024;
const TEXT_PREVIEW_EXTENSIONS: [&str; 12] = [
    "md", "txt", "csv", "json", "yaml", "yml", "toml", "xml", "html", "css", "js", "ts",
];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArtifactVersionsListArgs {
    pub project_id: i64,
    pub id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveArtifactVersionArgs {
    pub project_id: i64,
    pub id: String,
    #[serde(default)]
    pub label: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RestoreArtifactVersionArgs {
    pub project_id: i64,
    pub id: String,
    pub version_id: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DuplicateArtifactArgs {
    pub project_id: i64,
    pub id: String,
}

pub(crate) fn list_artifact_versions_exec(
    app: &AppHandle,
    args: ArtifactVersionsListArgs,
) -> Result<Vec<ArtifactVersion>, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.list_artifact_versions(args.project_id, &args.id)
        .map_err(|error| error.to_string())
}

pub(crate) fn save_artifact_version_exec(
    app: &AppHandle,
    args: SaveArtifactVersionArgs,
) -> Result<ArtifactVersion, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.save_artifact_version(
        args.project_id,
        &args.id,
        args.label.as_deref(),
        args.author.as_deref(),
    )
    .map_err(|error| error.to_string())
}

pub(crate) fn restore_artifact_version_exec(
    app: &AppHandle,
    args: RestoreArtifactVersionArgs,
) -> Result<ArtifactDocument, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let document = db
        .restore_artifact_version(args.project_id, &args.id, args.version_id)
        .map_err(|error| error.to_string())?;
    let document = mirror_prototype_body(app, db, args.project_id, document)?;
    notify_artifacts_changed(app, args.project_id);
    Ok(document)
}

pub(crate) fn duplicate_artifact_exec(
    app: &AppHandle,
    args: DuplicateArtifactArgs,
) -> Result<ArtifactDocument, String> {
    let locale = locale_from_app(app);
    let suffix = i18n::text(locale, "artifacts.duplicateSuffix");
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let document = db
        .duplicate_artifact_document(args.project_id, &args.id, suffix)
        .map_err(|error| error.to_string())?;
    let document = mirror_prototype_body(app, db, args.project_id, document)?;
    notify_artifacts_changed(app, args.project_id);
    Ok(document)
}

#[tauri::command]
pub fn list_artifact_versions(
    app: AppHandle,
    project_id: i64,
    id: String,
) -> Result<Vec<ArtifactVersion>, String> {
    list_artifact_versions_exec(&app, ArtifactVersionsListArgs { project_id, id })
}

#[tauri::command]
pub fn save_artifact_version(
    app: AppHandle,
    project_id: i64,
    id: String,
    label: Option<String>,
    author: Option<String>,
) -> Result<ArtifactVersion, String> {
    save_artifact_version_exec(&app, SaveArtifactVersionArgs { project_id, id, label, author })
}

#[tauri::command]
pub fn restore_artifact_version(
    app: AppHandle,
    project_id: i64,
    id: String,
    version_id: i64,
) -> Result<ArtifactDocument, String> {
    restore_artifact_version_exec(&app, RestoreArtifactVersionArgs { project_id, id, version_id })
}

#[tauri::command]
pub fn duplicate_artifact(
    app: AppHandle,
    project_id: i64,
    id: String,
) -> Result<ArtifactDocument, String> {
    duplicate_artifact_exec(&app, DuplicateArtifactArgs { project_id, id })
}

pub(crate) fn artifact_card_marker(document: &ArtifactDocument) -> String {
    artifact_entity_card(document)
}

fn read_text_attachment_body(path: &str) -> Option<String> {
    let file_path = Path::new(path);
    let ext = file_path.extension()?.to_str()?.to_ascii_lowercase();
    if !TEXT_PREVIEW_EXTENSIONS.contains(&ext.as_str()) {
        return None;
    }
    let meta = fs::metadata(file_path).ok()?;
    if meta.len() > TEXT_ATTACHMENT_MAX_BYTES {
        return None;
    }
    fs::read_to_string(file_path).ok()
}

// Ao enviar documentos ou arquivos na conversa (sem ser apenas @referência), salva em Artefatos e devolve os marcadores de preview.
pub(crate) fn save_attachments_as_artifacts(
    app: &AppHandle,
    db: &Db,
    project_id: i64,
    attachments: &[Attachment],
) -> Vec<String> {
    let mut markers = Vec::new();
    for attachment in attachments {
        let body = read_text_attachment_body(&attachment.path);
        let created = db.create_artifact_document(
            project_id,
            NewArtifactDocument {
                kind: "arquivo".to_string(),
                title: attachment.name.clone(),
                summary: None,
                body,
                file_path: Some(attachment.path.clone()),
                tags: Vec::new(),
                tabs: None,
                author: Some("user".to_string()),
                group_id: None,
            },
        );
        if let Ok(document) = created {
            markers.push(artifact_card_marker(&document));
        }
    }
    if !markers.is_empty() {
        notify_artifacts_changed(app, project_id);
    }
    markers
}
