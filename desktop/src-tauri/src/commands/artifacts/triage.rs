use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use super::shared::notify_artifacts_changed;
use crate::commands::firecrawl::project_file;
use crate::db::{AgentComplement, ArtifactDocument, DbState};
use crate::i18n::{self, locale_from_app, Locale};
use crate::orchestrator::artifact_triage::{triage_access, triage_content, TriageRequest};
use crate::reader::{self, ReadError};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TriageArtifactArgs {
    pub project_id: i64,
    pub id: String,
    #[serde(default)]
    pub instructions: Option<String>,
    // Só a tela preenche, depois de avisar do risco: um agente não pode se autorizar pelos argumentos.
    #[serde(skip)]
    pub allow_open: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArtifactTriageAccess {
    pub isolated: bool,
    pub allowed: bool,
    pub provider: Option<String>,
}

fn open_triage_allowed(app: &AppHandle) -> Result<bool, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.open_triage_allowed().map_err(|error| error.to_string())
}

// Diz se a triagem roda sem ferramentas; quando não roda, qual provedor responderia e se o usuário já aceitou o risco.
pub(crate) fn get_artifact_triage_access_exec(app: &AppHandle) -> Result<ArtifactTriageAccess, String> {
    let access = triage_access(app)?;
    Ok(ArtifactTriageAccess {
        isolated: access.isolated,
        allowed: open_triage_allowed(app)?,
        provider: access.provider,
    })
}

async fn content_of(
    app: &AppHandle,
    project_id: i64,
    document: &ArtifactDocument,
    locale: Locale,
) -> Result<String, String> {
    if !document.body.trim().is_empty() {
        return Ok(document.body.clone());
    }
    let Some(path) = document.file_path.as_deref() else {
        return Err(i18n::text(locale, "commandsExt.artifacts.triageNoContent").to_string());
    };
    let file = project_file(app, Some(project_id), path, locale)?;
    let text = reader::file_to_text(file, locale).await.map_err(|error| match error {
        ReadError::Failed(reason) | ReadError::NeedsCloud(reason) => reason,
    })?;
    if text.trim().is_empty() {
        return Err(i18n::text(locale, "commandsExt.artifacts.triageNoContent").to_string());
    }
    Ok(text)
}

pub(crate) async fn triage_artifact_exec(
    app: &AppHandle,
    args: TriageArtifactArgs,
) -> Result<ArtifactDocument, String> {
    let locale = locale_from_app(app);
    let document = {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        db.triageable_artifact(args.project_id, &args.id).map_err(|error| error.to_string())?
    };
    let content = content_of(app, args.project_id, &document, locale).await?;
    let reply = triage_content(
        app,
        TriageRequest {
            project_id: args.project_id,
            title: &document.title,
            source: document.source_url.as_deref().or(document.file_path.as_deref()),
            content: &content,
            instructions: args.instructions.as_deref(),
            allow_open: args.allow_open || open_triage_allowed(app)?,
        },
    )
    .await?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let document = db
        .save_agent_complement(
            args.project_id,
            &args.id,
            AgentComplement {
                main_tab_title: i18n::text(locale, "commandsExt.artifacts.mainTab").to_string(),
                tab_title: i18n::text(locale, "commandsExt.artifacts.agentTab").to_string(),
                text: reply.text,
                agent: reply.agent.to_string(),
            },
        )
        .map_err(|error| error.to_string())?;
    notify_artifacts_changed(app, args.project_id);
    Ok(document)
}

#[tauri::command]
pub async fn triage_artifact(
    app: AppHandle,
    project_id: i64,
    id: String,
    instructions: Option<String>,
    allow_open: Option<bool>,
) -> Result<ArtifactDocument, String> {
    let allow_open = allow_open.unwrap_or(false);
    triage_artifact_exec(&app, TriageArtifactArgs { project_id, id, instructions, allow_open }).await
}

#[tauri::command]
pub async fn get_artifact_triage_access(app: AppHandle) -> Result<ArtifactTriageAccess, String> {
    get_artifact_triage_access_exec(&app)
}
