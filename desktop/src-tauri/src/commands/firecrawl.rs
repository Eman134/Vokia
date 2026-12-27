use std::path::PathBuf;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tauri::{AppHandle, Manager};
use tokio::time::timeout;

use crate::db::DbState;
use crate::events::Agent;
use crate::firecrawl::{self, FirecrawlBackend, FirecrawlConsent, FirecrawlStatus};
use crate::attachments;
use crate::commands::artifacts::artifact_files_dir;
use crate::i18n::{self, locale_from_app, Locale};
use crate::projects::worktree;
use crate::reader::{self, ReadError};
use crate::mcp::{ExternalMcpServer, McpToolClient};
use crate::orchestrator::firecrawl_consent::request_consent;
use crate::orchestrator::web_search::truncate_chars;
use crate::state::AppState;

const CALL_TIMEOUT: Duration = Duration::from_secs(120);
// Uma página raspada pode ter centenas de KB; o teto protege o contexto de quem chamou.
const MAX_RESPONSE_CHARS: usize = 40_000;
const URL_ARG: &str = "url";
const ONLY_MAIN_CONTENT_ARG: &str = "onlyMainContent";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FirecrawlArgs {
    pub tool: String,
    #[serde(default)]
    pub arguments: Option<Value>,
    #[serde(default)]
    pub project_id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveFirecrawlSettingsArgs {
    pub consent: FirecrawlConsent,
    // Ausente mantém a chave gravada; texto vazio a remove.
    #[serde(default)]
    pub api_key: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ReadEngine {
    Vokia,
    Firecrawl,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct FirecrawlResponse {
    pub engine: ReadEngine,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backend: Option<FirecrawlBackend>,
    pub tool: String,
    pub text: String,
    pub truncated: bool,
}

const NO_PROJECT: i64 = 0;

// Quem pediu a leitura e, se fala numa thread avulsa, qual: o consentimento é perguntado ali.
#[derive(Clone, Copy)]
pub(crate) struct Requester<'a> {
    pub agent: &'a Agent,
    pub room_id: Option<&'a str>,
}

// Scrape e parse rodam no Vokia, sem consentimento: só o GET da página sai da máquina. A Firecrawl entra
// para as ferramentas que só ela tem (search, map, crawl) e quando a leitura local não basta (OCR, JS, bloqueio).
pub(crate) async fn firecrawl_exec(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    room_id: Option<&str>,
    args: FirecrawlArgs,
) -> Result<FirecrawlResponse, String> {
    let requester = caller.map(|agent| Requester { agent, room_id });
    firecrawl_read(app, requester, bound_project_id, args, MAX_RESPONSE_CHARS).await
}

// O teto da resposta protege o contexto do agente; quem grava o texto no banco pede um maior.
pub(crate) async fn firecrawl_read(
    app: &AppHandle,
    requester: Option<Requester<'_>>,
    bound_project_id: Option<i64>,
    args: FirecrawlArgs,
    max_chars: usize,
) -> Result<FirecrawlResponse, String> {
    let locale = locale_from_app(app);
    let tool = args.tool.trim().to_string();
    if tool.is_empty() {
        return Err(i18n::text(locale, "commands.firecrawl.missingTool").to_string());
    }
    let project_id = bound_project_id.or(args.project_id);
    let settings = {
        let state = app.state::<DbState>();
        firecrawl::load_settings(state.require().map_err(|error| error.to_string())?)
    };
    let arguments = args.arguments.unwrap_or_else(|| json!({}));

    let native_shortfall = match native_read(app, &tool, &arguments, project_id, locale).await? {
        None => None,
        Some(Ok(text)) => return Ok(respond(ReadEngine::Vokia, None, tool, &text, max_chars)),
        Some(Err(ReadError::Failed(message))) => return Err(message),
        Some(Err(ReadError::NeedsCloud(reason))) => Some(reason),
    };
    let with_reason = |message: String| match &native_shortfall {
        Some(reason) => format!("{reason}\n\n{message}"),
        None => message,
    };
    ensure_consent(app, requester, project_id, &tool, settings.consent, locale).map_err(with_reason)?;

    let (backend, server) = firecrawl::resolve(&settings);
    let call = async {
        // Com `filePath` o Vokia envia o arquivo direto ao /v2/parse: o fluxo hospedado em duas fases
        // exigiria que o agente fizesse o upload por conta própria.
        match firecrawl::file_path_argument(&arguments).filter(|_| tool == firecrawl::PARSE_TOOL) {
            Some(raw_path) => {
                let file = project_file(app, project_id, raw_path, locale)?;
                firecrawl::parse_file(
                    &firecrawl::api_base(backend),
                    settings.api_key(),
                    &file,
                    &arguments,
                )
                .await
            }
            None => call_tool(&server, &tool, arguments.clone()).await,
        }
    };
    let raw = timeout(CALL_TIMEOUT, call)
        .await
        .map_err(|_| timeout_error(locale))??;
    Ok(respond(ReadEngine::Firecrawl, Some(backend), tool, &raw, max_chars))
}

// `None` quando a ferramenta não tem versão local e vai direto à Firecrawl.
async fn native_read(
    app: &AppHandle,
    tool: &str,
    arguments: &Value,
    project_id: Option<i64>,
    locale: Locale,
) -> Result<Option<Result<String, ReadError>>, String> {
    let outcome = if tool == firecrawl::SCRAPE_TOOL {
        let url = arguments
            .get(URL_ARG)
            .and_then(Value::as_str)
            .ok_or_else(|| i18n::text(locale, "commands.firecrawl.missingUrl").to_string())?;
        let only_main_content = arguments
            .get(ONLY_MAIN_CONTENT_ARG)
            .and_then(Value::as_bool)
            .unwrap_or(true);
        timeout(CALL_TIMEOUT, reader::scrape(url, only_main_content, locale)).await
    } else if let Some(raw_path) = firecrawl::file_path_argument(arguments).filter(|_| tool == firecrawl::PARSE_TOOL) {
        let file = project_file(app, project_id, raw_path, locale)?;
        reader::ensure_supported(&file, locale)?;
        timeout(CALL_TIMEOUT, reader::document_to_markdown(file, locale)).await
    } else {
        return Ok(None);
    };
    outcome.map(Some).map_err(|_| timeout_error(locale))
}

fn ensure_consent(
    app: &AppHandle,
    requester: Option<Requester<'_>>,
    project_id: Option<i64>,
    tool: &str,
    consent: FirecrawlConsent,
    locale: Locale,
) -> Result<(), String> {
    // A thread sem projeto também tem onde perguntar.
    let project_id = project_id.or_else(|| requester.and_then(|requester| requester.room_id).map(|_| NO_PROJECT));
    match (consent, requester, project_id) {
        (FirecrawlConsent::Granted, _, _) => Ok(()),
        (FirecrawlConsent::Declined, _, _) => {
            Err(i18n::text(locale, "commands.firecrawl.consentDeclined").to_string())
        }
        (FirecrawlConsent::Pending, Some(requester), Some(project_id)) => {
            request_consent(app, &app.state::<AppState>(), requester.agent, project_id, requester.room_id, tool)
                .map_err(|error| error.to_string())?;
            Err(i18n::text(locale, "commands.firecrawl.consentRequested").to_string())
        }
        (FirecrawlConsent::Pending, _, _) => {
            Err(i18n::text(locale, "commands.firecrawl.consentPending").to_string())
        }
    }
}

fn respond(engine: ReadEngine, backend: Option<FirecrawlBackend>, tool: String, raw: &str, max_chars: usize) -> FirecrawlResponse {
    let text = truncate_chars(raw, max_chars);
    FirecrawlResponse {
        engine,
        backend,
        tool,
        truncated: text.len() != raw.len(),
        text,
    }
}

fn timeout_error(locale: Locale) -> String {
    i18n::text(locale, "commands.firecrawl.readTimeout").to_string()
}

pub(crate) fn get_firecrawl_status_exec(app: &AppHandle) -> Result<FirecrawlStatus, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    Ok(firecrawl::status(&firecrawl::load_settings(db)))
}

pub(crate) fn save_firecrawl_settings_exec(
    app: &AppHandle,
    args: SaveFirecrawlSettingsArgs,
) -> Result<FirecrawlStatus, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let mut settings = firecrawl::load_settings(db);
    settings.consent = args.consent;
    if let Some(key) = args.api_key {
        let key = key.trim();
        settings.api_key = (!key.is_empty()).then(|| key.to_string());
    }
    firecrawl::save_settings(db, &settings).map_err(|error| error.to_string())?;
    Ok(firecrawl::status(&settings))
}

pub(crate) fn project_file(
    app: &AppHandle,
    project_id: Option<i64>,
    raw_path: &str,
    locale: Locale,
) -> Result<PathBuf, String> {
    let project_id = project_id.ok_or_else(|| {
        i18n::text(locale, "commands.firecrawl.missingProjectId").to_string()
    })?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let project_dir = PathBuf::from(db.project(project_id).map_err(|error| error.to_string())?.path);
    let data_dir = app.path().app_data_dir().map_err(|error| error.to_string())?;
    let attachments = attachments::project_dir(&data_dir, project_id).map_err(|error| error.to_string())?;
    let roots = [
        project_dir.clone(),
        attachments,
        worktree::project_worktrees_dir(&data_dir, project_id),
        artifact_files_dir(app, project_id)?,
    ];
    reader::locate_project_file(raw_path, &project_dir, &roots, locale)
}

async fn call_tool(server: &ExternalMcpServer, tool: &str, arguments: Value) -> Result<String, String> {
    let mut client = McpToolClient::connect(server).await?;
    let result = client.call_tool(tool, arguments).await;
    client.close().await;
    result
}

#[tauri::command]
pub fn get_firecrawl_status(app: AppHandle) -> Result<FirecrawlStatus, String> {
    get_firecrawl_status_exec(&app)
}

#[tauri::command]
pub fn save_firecrawl_settings(
    app: AppHandle,
    consent: FirecrawlConsent,
    api_key: Option<String>,
) -> Result<FirecrawlStatus, String> {
    save_firecrawl_settings_exec(&app, SaveFirecrawlSettingsArgs { consent, api_key })
}
