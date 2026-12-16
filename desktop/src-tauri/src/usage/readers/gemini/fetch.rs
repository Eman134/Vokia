use std::time::Duration;

use reqwest::StatusCode;
use serde_json::{json, Value as Json};

use super::super::{build_http_client, resolve_endpoint_url, UsageReadError};
use super::config::{GeminiReaderConfig, DEFAULT_LOAD_CODE_ASSIST_URL, DEFAULT_RETRIEVE_QUOTA_URL};
use super::quota::parse_quota_summary_json;
use super::token::read_valid_oauth_token;
use crate::usage::model::ProviderPlanUsage;

const LOAD_ENDPOINT: &str = "loadCodeAssist";
const QUOTA_ENDPOINT: &str = "retrieveUserQuotaSummary";

fn extract_companion_project(body: &str) -> Result<Option<String>, UsageReadError> {
    let value: Json = serde_json::from_str(body).map_err(|err| {
        UsageReadError::new(format!("Resposta JSON inválida de loadCodeAssist: {err}"))
    })?;
    let project = value
        .get("cloudaicompanionProject")
        .and_then(|field| {
            field
                .as_str()
                .or_else(|| field.get("id").and_then(Json::as_str))
        })
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Ok(project)
}

fn check_google_status(endpoint: &str, status: StatusCode) -> Result<(), UsageReadError> {
    if status == StatusCode::TOO_MANY_REQUESTS {
        return Err(UsageReadError::rate_limited(format!(
            "Limite de requisições (HTTP 429) ao consultar {endpoint} do Gemini/Antigravity."
        )));
    }
    if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
        return Err(UsageReadError::new(format!(
            "Token OAuth do Antigravity recusado em {endpoint} (HTTP {}).",
            status.as_u16()
        )));
    }
    if !status.is_success() {
        return Err(UsageReadError::new(format!(
            "Endpoint {endpoint} do Gemini/Antigravity retornou HTTP {}.",
            status.as_u16()
        )));
    }
    Ok(())
}

// Cada chamada autenticada ao Google: o token nunca aparece nas mensagens de erro.
struct GoogleCall<'a> {
    client: &'a reqwest::Client,
    config: &'a GeminiReaderConfig,
    access_token: &'a str,
}

impl GoogleCall<'_> {
    async fn post(&self, endpoint: &str, url: &str, body: &Json) -> Result<String, UsageReadError> {
        let redact = |message: String| UsageReadError::redacted(message, &[self.access_token]);
        let response = self
            .client
            .post(url)
            .header("Authorization", format!("Bearer {}", self.access_token))
            .header("User-Agent", &self.config.user_agent)
            .json(body)
            .send()
            .await
            .map_err(|err| redact(format!("Falha de rede ao consultar {endpoint}: {err}")))?;
        check_google_status(endpoint, response.status())?;
        response
            .text()
            .await
            .map_err(|err| redact(format!("Falha ao ler resposta de {endpoint}: {err}")))
    }
}

async fn read_gemini_usage_http(
    config: &GeminiReaderConfig,
    now_ms: u64,
) -> Result<Option<ProviderPlanUsage>, UsageReadError> {
    let Some(access_token) = read_valid_oauth_token(&config.token_paths, now_ms)? else {
        return Ok(None);
    };
    let load_url = resolve_endpoint_url(
        DEFAULT_LOAD_CODE_ASSIST_URL,
        config.load_code_assist_url.as_deref(),
    )?;
    let quota_url = resolve_endpoint_url(
        DEFAULT_RETRIEVE_QUOTA_URL,
        config.retrieve_quota_url.as_deref(),
    )?;
    let client = build_http_client(config.timeout)?;
    let call = GoogleCall {
        client: &client,
        config,
        access_token: &access_token,
    };
    let redact = |err: UsageReadError| UsageReadError::redacted(err.message, &[&access_token]);

    let load_body = json!({
        "metadata": { "ideType": "IDE_UNSPECIFIED", "platform": "PLATFORM_UNSPECIFIED", "pluginType": "GEMINI" }
    });
    let load_text = call.post(LOAD_ENDPOINT, &load_url, &load_body).await?;
    let Some(project) = extract_companion_project(&load_text).map_err(redact)? else {
        return Ok(None);
    };
    let quota_text = call
        .post(QUOTA_ENDPOINT, &quota_url, &json!({ "project": project }))
        .await?;
    parse_quota_summary_json(&quota_text, now_ms).map_err(redact)
}

async fn read_usage_via_agy_cli(
    timeout: Duration,
    now_ms: u64,
) -> Result<Option<ProviderPlanUsage>, UsageReadError> {
    let mut command = crate::silent_process::configure_tokio_command(std::path::Path::new("agy"));
    command
        .args(["-p", "/usage", "--output-format", "json"])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    let output = tokio::time::timeout(timeout, command.output())
        .await
        .map_err(|_| UsageReadError::new("Timeout ao consultar `agy -p /usage`."))?
        .map_err(|err| UsageReadError::new(format!("Falha ao executar `agy -p /usage`: {err}")))?;
    if !output.status.success() {
        return Ok(None);
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_quota_summary_json(stdout.trim(), now_ms)
}

/// Queries Gemini / Antigravity plan quota via Google Cloud Code Assist:
/// 1. Skips (`Ok(None)`) when direct `GEMINI_API_KEY` (pay-as-you-go) is active.
/// 2. Reads a valid local `access_token` (`expiry > now + 60s`) from `antigravity-oauth-token`.
/// 3. Calls `POST loadCodeAssist` -> extracts `cloudaicompanionProject`.
/// 4. Calls `POST retrieveUserQuotaSummary` -> converts `groups[]` into `ProviderPlanUsage`.
pub async fn read_gemini_usage(
    config: &GeminiReaderConfig,
    now_ms: u64,
) -> Result<Option<ProviderPlanUsage>, UsageReadError> {
    if config.has_direct_api_key() {
        return Ok(None);
    }
    let custom_endpoints = config.uses_custom_endpoints();
    match read_gemini_usage_http(config, now_ms).await {
        Ok(Some(usage)) => Ok(Some(usage)),
        Ok(None) if !custom_endpoints => read_usage_via_agy_cli(config.timeout, now_ms).await,
        Ok(None) => Ok(None),
        Err(err) if !custom_endpoints => match read_usage_via_agy_cli(config.timeout, now_ms).await
        {
            Ok(Some(usage)) => Ok(Some(usage)),
            _ => Err(err),
        },
        Err(err) => Err(err),
    }
}
