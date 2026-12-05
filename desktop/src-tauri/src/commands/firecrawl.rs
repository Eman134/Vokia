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
use crate::i18n::{locale_from_app, tr, Locale};
use crate::projects::worktree;
use crate::reader::{self, ReadError};
use crate::mcp::{ExternalMcpServer, McpToolClient};
use crate::orchestrator::firecrawl_consent::request_consent;
use crate::orchestrator::web_search::{truncate_chars, RESTRICTED_NETWORK_ERROR};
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

// Scrape e parse rodam no Vokia, sem consentimento: só o GET da página sai da máquina. A Firecrawl entra
// para as ferramentas que só ela tem (search, map, crawl) e quando a leitura local não basta (OCR, JS, bloqueio).
pub(crate) async fn firecrawl_exec(
    app: &AppHandle,
    caller: Option<&Agent>,
    bound_project_id: Option<i64>,
    args: FirecrawlArgs,
) -> Result<FirecrawlResponse, String> {
    let locale = locale_from_app(app);
    let tool = args.tool.trim().to_string();
    if tool.is_empty() {
        return Err(tr(locale, "Informe a ferramenta em `tool`.", "Provide the tool in `tool`.").to_string());
    }
    let project_id = bound_project_id.or(args.project_id);
    let (settings, restricted) = {
        let state = app.state::<DbState>();
        let db = state.require().map_err(|error| error.to_string())?;
        (
            firecrawl::load_settings(db),
            project_id.is_some_and(|id| firecrawl::is_network_restricted(db, id)),
        )
    };
    let arguments = args.arguments.unwrap_or_else(|| json!({}));

    let native_shortfall = match native_read(app, &tool, &arguments, project_id, restricted, locale).await? {
        None => None,
        Some(Ok(text)) => return Ok(respond(ReadEngine::Vokia, None, tool, &text)),
        Some(Err(ReadError::Failed(message))) => return Err(message),
        Some(Err(ReadError::NeedsCloud(reason))) => Some(reason),
    };
    let with_reason = |message: String| match &native_shortfall {
        Some(reason) => format!("{reason}\n\n{message}"),
        None => message,
    };
    if restricted {
        return Err(with_reason(RESTRICTED_NETWORK_ERROR.to_string()));
    }
    ensure_consent(app, caller, project_id, &tool, settings.consent, locale).map_err(with_reason)?;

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
    Ok(respond(ReadEngine::Firecrawl, Some(backend), tool, &raw))
}

// `None` quando a ferramenta não tem versão local e vai direto à Firecrawl.
async fn native_read(
    app: &AppHandle,
    tool: &str,
    arguments: &Value,
    project_id: Option<i64>,
    restricted: bool,
    locale: Locale,
) -> Result<Option<Result<String, ReadError>>, String> {
    let outcome = if tool == firecrawl::SCRAPE_TOOL {
        if restricted {
            return Err(RESTRICTED_NETWORK_ERROR.to_string());
        }
        let url = arguments
            .get(URL_ARG)
            .and_then(Value::as_str)
            .ok_or_else(|| tr(locale, "Informe a URL em `arguments.url`.", "Provide the URL in `arguments.url`.").to_string())?;
        let only_main_content = arguments
            .get(ONLY_MAIN_CONTENT_ARG)
            .and_then(Value::as_bool)
            .unwrap_or(true);
        timeout(CALL_TIMEOUT, reader::scrape(url, only_main_content)).await
    } else if let Some(raw_path) = firecrawl::file_path_argument(arguments).filter(|_| tool == firecrawl::PARSE_TOOL) {
        let file = project_file(app, project_id, raw_path, locale)?;
        timeout(CALL_TIMEOUT, reader::document_to_markdown(file)).await
    } else {
        return Ok(None);
    };
    outcome.map(Some).map_err(|_| timeout_error(locale))
}

fn ensure_consent(
    app: &AppHandle,
    caller: Option<&Agent>,
    project_id: Option<i64>,
    tool: &str,
    consent: FirecrawlConsent,
    locale: Locale,
) -> Result<(), String> {
    match (consent, caller, project_id) {
        (FirecrawlConsent::Granted, _, _) => Ok(()),
        (FirecrawlConsent::Declined, _, _) => Err(tr(
            locale,
            "O usuário recusou a nuvem da Firecrawl. Siga sem ela; só o usuário pode ativá-la em Configurações › Pesquisa.",
            "The user declined the Firecrawl cloud. Continue without it; only the user can enable it in Settings › Search.",
        )
        .to_string()),
        (FirecrawlConsent::Pending, Some(agent), Some(project_id)) => {
            request_consent(app, &app.state::<AppState>(), agent, project_id, tool)
                .map_err(|error| error.to_string())?;
            Err(tr(
                locale,
                "Isso precisa da nuvem da Firecrawl, que depende do consentimento do usuário: a decisão foi aberta para ele. Siga sem ela ou encerre o turno; você recebe a resposta como um novo pedido.",
                "This needs the Firecrawl cloud, which requires the user's consent: a decision was opened for them. Continue without it or end your turn; you will get the answer as a new request.",
            )
            .to_string())
        }
        (FirecrawlConsent::Pending, _, _) => Err(tr(
            locale,
            "A nuvem da Firecrawl ainda não foi ativada. Ative em Configurações › Pesquisa.",
            "The Firecrawl cloud is not enabled yet. Enable it in Settings › Search.",
        )
        .to_string()),
    }
}

fn respond(engine: ReadEngine, backend: Option<FirecrawlBackend>, tool: String, raw: &str) -> FirecrawlResponse {
    let text = truncate_chars(raw, MAX_RESPONSE_CHARS);
    FirecrawlResponse {
        engine,
        backend,
        tool,
        truncated: text.len() != raw.len(),
        text,
    }
}

fn timeout_error(locale: Locale) -> String {
    tr(locale, "Tempo limite excedido na leitura.", "Read timed out.").to_string()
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

fn project_file(
    app: &AppHandle,
    project_id: Option<i64>,
    raw_path: &str,
    locale: Locale,
) -> Result<PathBuf, String> {
    let project_id = project_id.ok_or_else(|| {
        tr(locale, "Informe o projeto em `projectId` para ler arquivos.", "Provide `projectId` to read files.")
            .to_string()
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
    ];
    reader::resolve_project_file(raw_path, &project_dir, &roots, locale)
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
