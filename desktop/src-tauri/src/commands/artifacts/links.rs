use serde::Deserialize;
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};

use super::shared::{notify_artifacts_changed, ArtifactRefArgs};
use crate::commands::firecrawl::{firecrawl_read, FirecrawlArgs};
use crate::commands::tweet;
use crate::db::{
    ArtifactDocument, DbState, LinkExtraction, NewArtifactDocument, ARTIFACT_BODY_MAX_CHARS, KIND_LINK,
};
use crate::firecrawl::SCRAPE_TOOL;
use crate::i18n::{self, locale_from_app};
use crate::orchestrator::web_search::truncate_chars;

const TITLE_MAX_CHARS: usize = 200;
const ERROR_MAX_CHARS: usize = 1000;
const FRONT_MATTER_FENCE: &str = "---";
const FRONT_MATTER_TITLE: &str = "title:";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ImportArtifactLinkArgs {
    pub project_id: i64,
    pub url: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub group_id: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
}

struct ExtractedPage {
    title: Option<String>,
    body: String,
}

impl ExtractedPage {
    // O leitor local devolve front matter + Markdown; a Firecrawl, o JSON do scrape.
    fn parse(raw: &str) -> Self {
        if let Ok(Value::Object(page)) = serde_json::from_str::<Value>(raw) {
            if let Some(markdown) = page.get("markdown").and_then(Value::as_str) {
                let title = page.get("metadata").and_then(|metadata| metadata.get("title")).and_then(Value::as_str);
                return Self { title: title.map(str::to_string), body: markdown.trim().to_string() };
            }
        }
        let Some((header, body)) = raw
            .strip_prefix(FRONT_MATTER_FENCE)
            .and_then(|rest| rest.split_once(&format!("\n{FRONT_MATTER_FENCE}\n")))
        else {
            return Self { title: None, body: raw.trim().to_string() };
        };
        let title = header
            .lines()
            .find_map(|line| line.strip_prefix(FRONT_MATTER_TITLE))
            .map(|title| title.trim().to_string());
        Self { title, body: body.trim().to_string() }
    }
}

async fn read_page(app: &AppHandle, project_id: i64, url: &str) -> Result<(ExtractedPage, bool), String> {
    if tweet::is_tweet_url(url) {
        if let Some((title, body)) = tweet::tweet_document(url).await {
            return Ok((ExtractedPage { title: Some(title), body }, false));
        }
    }
    let args = FirecrawlArgs {
        tool: SCRAPE_TOOL.to_string(),
        arguments: Some(json!({ "url": url })),
        project_id: Some(project_id),
    };
    // Sem agente chamador: a falta de consentimento para a nuvem vira o motivo gravado, não uma decisão aberta.
    firecrawl_read(app, None, Some(project_id), args, ARTIFACT_BODY_MAX_CHARS)
        .await
        .map(|response| (ExtractedPage::parse(&response.text), response.truncated))
}

async fn extract(app: &AppHandle, project_id: i64, url: &str) -> LinkExtraction {
    match read_page(app, project_id, url).await {
        Ok((page, truncated)) => LinkExtraction {
            title: page.title.filter(|title| !title.is_empty()).map(|title| truncate_chars(&title, TITLE_MAX_CHARS)),
            body: page.body,
            error: truncated.then(|| {
                let limit = ARTIFACT_BODY_MAX_CHARS.to_string();
                i18n::format(locale_from_app(app), "commandsExt.artifacts.linkTruncated", &[("limit", &limit)])
            }),
        },
        Err(reason) => LinkExtraction {
            title: None,
            body: String::new(),
            error: Some(truncate_chars(&reason, ERROR_MAX_CHARS)),
        },
    }
}

async fn refresh(app: &AppHandle, link: ArtifactDocument, project_id: i64) -> Result<ArtifactDocument, String> {
    let url = link.source_url.as_deref().unwrap_or_default();
    let extraction = extract(app, project_id, url).await;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let document = db
        .save_link_extraction(project_id, &link.id, extraction, link.author.as_deref())
        .map_err(|error| error.to_string())?;
    notify_artifacts_changed(app, project_id);
    Ok(document)
}

// O link é gravado mesmo quando a página não pôde ser lida: o motivo vai em `extractionError`.
// Um endereço que já está no projeto não vira outro artefato; se tinha falhado, é lido de novo.
pub(crate) async fn import_artifact_link_exec(
    app: &AppHandle,
    args: ImportArtifactLinkArgs,
) -> Result<ArtifactDocument, String> {
    let (url, existing) = {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        db.project(args.project_id).map_err(|error| error.to_string())?;
        let url = crate::db::required_source_url(&args.url).map_err(|error| error.to_string())?;
        let existing = db.find_link_artifact(args.project_id, &url).map_err(|error| error.to_string())?;
        (url, existing)
    };
    match existing {
        Some(link) if link.body.is_empty() => return refresh(app, link, args.project_id).await,
        Some(link) => return Ok(link),
        None => {}
    }
    let page = extract(app, args.project_id, &url).await;
    let title = [args.title, page.title]
        .into_iter()
        .flatten()
        .map(|title| title.trim().to_string())
        .find(|title| !title.is_empty())
        .unwrap_or_else(|| url.clone());
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let document = db
        .create_artifact_document(
            args.project_id,
            NewArtifactDocument {
                kind: KIND_LINK.to_string(),
                title: truncate_chars(&title, TITLE_MAX_CHARS),
                body: Some(page.body),
                source_url: Some(url),
                extraction_error: page.error,
                author: args.author,
                group_id: args.group_id,
                ..NewArtifactDocument::default()
            },
        )
        .map_err(|error| error.to_string())?;
    notify_artifacts_changed(app, args.project_id);
    Ok(document)
}

pub(crate) async fn refresh_artifact_link_exec(
    app: &AppHandle,
    args: ArtifactRefArgs,
) -> Result<ArtifactDocument, String> {
    let link = {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        db.link_artifact(args.project_id, &args.id).map_err(|error| error.to_string())?
    };
    refresh(app, link, args.project_id).await
}

#[tauri::command]
pub async fn import_artifact_link(
    app: AppHandle,
    project_id: i64,
    url: String,
    title: Option<String>,
) -> Result<ArtifactDocument, String> {
    let args = ImportArtifactLinkArgs { project_id, url, title, group_id: None, author: None };
    import_artifact_link_exec(&app, args).await
}

#[tauri::command]
pub async fn refresh_artifact_link(app: AppHandle, project_id: i64, id: String) -> Result<ArtifactDocument, String> {
    refresh_artifact_link_exec(&app, ArtifactRefArgs { project_id, id }).await
}
