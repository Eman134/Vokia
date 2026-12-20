use std::time::Duration;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::i18n::{self, Locale};
use crate::provider_env::global_provider_env_map;

pub const API_KEY_ENV: &str = "LINEAR_API_KEY";
pub const KEY_VAULT_OWNER: &str = "issue-sync:linear";
const API_URL_ENV: &str = "VOKIA_LINEAR_API_URL";
const DEFAULT_API_URL: &str = "https://api.linear.app/graphql";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const LIST_LIMIT: u32 = 50;
const FINISHED_STATE_TYPES: [&str; 2] = ["completed", "canceled"];
const COMPLETED_STATE_TYPE: &str = "completed";

const LIST_QUERY: &str = "query($filter: IssueFilter, $first: Int) { \
    issues(first: $first, filter: $filter, orderBy: updatedAt) { \
        nodes { identifier title url description state { name type } labels { nodes { name } } creator { name } } } }";
const ISSUE_QUERY: &str = "query($id: String!) { issue(id: $id) { id state { type } \
    team { states { nodes { id type position } } } } }";
const COMMENT_MUTATION: &str = "mutation($issueId: String!, $body: String!) { \
    commentCreate(input: { issueId: $issueId, body: $body }) { success } }";
const COMPLETE_MUTATION: &str = "mutation($id: String!, $stateId: String!) { \
    issueUpdate(id: $id, input: { stateId: $stateId }) { success } }";

#[derive(Debug)]
pub enum LinearError {
    MissingKey,
    Http(String),
    Api(String),
    NotFound(String),
    NoCompletedState(String),
}

impl LinearError {
    pub fn localized(&self, locale: Locale) -> String {
        let key = |name: &str| format!("issueSync.errors.{name}");
        match self {
            LinearError::MissingKey => i18n::format(locale, &key("linearMissingKey"), &[("env", API_KEY_ENV)]),
            LinearError::Http(detail) => i18n::format(locale, &key("linearHttp"), &[("detail", detail)]),
            LinearError::Api(detail) => i18n::format(locale, &key("linearApi"), &[("detail", detail)]),
            LinearError::NotFound(issue) => i18n::format(locale, &key("linearNotFound"), &[("issue", issue)]),
            LinearError::NoCompletedState(issue) => {
                i18n::format(locale, &key("linearNoCompletedState"), &[("issue", issue)])
            }
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct LinearIssue {
    pub identifier: String,
    pub title: String,
    pub url: String,
    pub description: Option<String>,
    pub state: LinearState,
    labels: LinearLabels,
    creator: Option<LinearCreator>,
}

#[derive(Debug, Deserialize)]
pub struct LinearState {
    pub name: String,
}

#[derive(Debug, Deserialize)]
struct LinearLabels {
    nodes: Vec<LinearLabel>,
}

#[derive(Debug, Deserialize)]
struct LinearLabel {
    name: String,
}

#[derive(Debug, Deserialize)]
struct LinearCreator {
    name: String,
}

impl LinearIssue {
    pub fn label_names(&self) -> Vec<String> {
        self.labels.nodes.iter().map(|label| label.name.clone()).collect()
    }

    pub fn author(&self) -> Option<String> {
        self.creator.as_ref().map(|creator| creator.name.clone())
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum CompleteOutcome {
    Completed,
    AlreadyFinished,
}

pub fn api_key_configured() -> bool {
    api_key().is_some()
}

// A variável de ambiente tem precedência; sem ela vale a chave guardada no cofre do Vokia.
fn api_key() -> Option<String> {
    let usable = |key: String| Some(key.trim().to_string()).filter(|key| !key.is_empty());
    std::env::var(API_KEY_ENV)
        .ok()
        .and_then(usable)
        .or_else(|| global_provider_env_map(KEY_VAULT_OWNER).remove(API_KEY_ENV).and_then(usable))
}

async fn graphql(query: &str, variables: Value) -> Result<Value, LinearError> {
    let key = api_key().ok_or(LinearError::MissingKey)?;
    let url = std::env::var(API_URL_ENV).unwrap_or_else(|_| DEFAULT_API_URL.to_string());
    crate::tls::install_crypto_provider();
    let client = reqwest::Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|error| LinearError::Http(error.to_string()))?;
    let response = client
        .post(url)
        .header("Authorization", key)
        .json(&json!({ "query": query, "variables": variables }))
        .send()
        .await
        .map_err(|error| LinearError::Http(error.to_string()))?;
    let status = response.status();
    let body: Value = response
        .json()
        .await
        .map_err(|error| LinearError::Http(format!("{status}: {error}")))?;
    if let Some(message) = body["errors"][0]["message"].as_str() {
        return Err(LinearError::Api(message.to_string()));
    }
    if !status.is_success() {
        return Err(LinearError::Http(status.to_string()));
    }
    Ok(body["data"].clone())
}

pub async fn list_open_issues(
    team_key: Option<&str>,
    search: Option<&str>,
) -> Result<Vec<LinearIssue>, LinearError> {
    let mut filter = json!({ "state": { "type": { "nin": FINISHED_STATE_TYPES } } });
    if let Some(team) = team_key {
        filter["team"] = json!({ "key": { "eqIgnoreCase": team } });
    }
    if let Some(text) = search.map(str::trim).filter(|text| !text.is_empty()) {
        filter["title"] = json!({ "containsIgnoreCase": text });
    }
    let data = graphql(LIST_QUERY, json!({ "filter": filter, "first": LIST_LIMIT })).await?;
    serde_json::from_value(data["issues"]["nodes"].clone()).map_err(|error| LinearError::Api(error.to_string()))
}

// Comenta e leva a issue ao primeiro estado "completed" do time; issue já concluída ou cancelada fica como está.
pub async fn complete_issue(identifier: &str, comment: &str) -> Result<CompleteOutcome, LinearError> {
    let data = graphql(ISSUE_QUERY, json!({ "id": identifier })).await?;
    let issue = &data["issue"];
    let id = issue["id"]
        .as_str()
        .ok_or_else(|| LinearError::NotFound(identifier.to_string()))?;
    let state_type = issue["state"]["type"].as_str().unwrap_or_default();
    if FINISHED_STATE_TYPES.contains(&state_type) {
        return Ok(CompleteOutcome::AlreadyFinished);
    }
    let completed = first_completed_state(&issue["team"]["states"]["nodes"])
        .ok_or_else(|| LinearError::NoCompletedState(identifier.to_string()))?;
    graphql(COMMENT_MUTATION, json!({ "issueId": id, "body": comment })).await?;
    graphql(COMPLETE_MUTATION, json!({ "id": id, "stateId": completed })).await?;
    Ok(CompleteOutcome::Completed)
}

fn first_completed_state(states: &Value) -> Option<String> {
    states
        .as_array()?
        .iter()
        .filter(|state| state["type"].as_str() == Some(COMPLETED_STATE_TYPE))
        .min_by(|a, b| {
            let position = |state: &Value| state["position"].as_f64().unwrap_or(f64::MAX);
            position(a).total_cmp(&position(b))
        })
        .and_then(|state| state["id"].as_str().map(str::to_string))
}
