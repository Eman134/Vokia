use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::i18n::{self, Locale};

use super::process::{run, tail, RunError};
use super::worktree::BRANCH_PREFIX;

const GH_PROGRAM: &str = "gh";
const GH_TIMEOUT: Duration = Duration::from_secs(30);
const DEFAULT_LIST_LIMIT: u32 = 30;
const MAX_LIST_LIMIT: u32 = 100;
const BRANCH_SLUG_MAX_CHARS: usize = 40;
const OPEN_STATE: &str = "OPEN";
const NOT_AUTHENTICATED_MARKER: &str = "gh auth login";
const NOT_FOUND_MARKERS: [&str; 3] = [
    "Could not resolve to",
    "HTTP 404",
    "no pull requests found",
];
const ISSUE_FIELDS: &str = "number,title,url,state,labels,author,body";
const PULL_FIELDS: &str = "number,title,url,state,labels,author,headRefName,isDraft";
const PULL_DETAIL_FIELDS: &str = "number,title,url,state,labels,author,headRefName,isDraft,body";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum GithubItemKind {
    Issue,
    Pr,
}

impl GithubItemKind {
    fn gh_noun(self) -> &'static str {
        match self {
            GithubItemKind::Issue => "issue",
            GithubItemKind::Pr => "pr",
        }
    }

    fn fields(self, detail: bool) -> &'static str {
        match (self, detail) {
            (GithubItemKind::Issue, _) => ISSUE_FIELDS,
            (GithubItemKind::Pr, false) => PULL_FIELDS,
            (GithubItemKind::Pr, true) => PULL_DETAIL_FIELDS,
        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GithubItem {
    pub kind: GithubItemKind,
    pub number: u64,
    pub title: String,
    pub url: String,
    pub state: String,
    pub labels: Vec<String>,
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub head_branch: Option<String>,
    pub is_draft: bool,
    pub suggested_branch: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct GhItem {
    number: u64,
    title: String,
    url: String,
    state: String,
    #[serde(default)]
    labels: Vec<GhLabel>,
    author: Option<GhAuthor>,
    body: Option<String>,
    head_ref_name: Option<String>,
    #[serde(default)]
    is_draft: bool,
}

#[derive(Deserialize)]
struct GhIssueState {
    state: String,
}

#[derive(Deserialize)]
struct GhLabel {
    name: String,
}

#[derive(Deserialize)]
struct GhAuthor {
    login: String,
}

#[derive(Debug)]
pub enum GithubItemError {
    GhNotInstalled,
    NotAuthenticated,
    InvalidReference(String),
    NotFound(String),
    Gh(String),
}

impl GithubItemError {
    pub fn localized(&self, locale: Locale) -> String {
        let key = |name: &str| format!("cardWorkspace.errors.{name}");
        match self {
            GithubItemError::GhNotInstalled => i18n::text(locale, &key("ghNotInstalled")).to_string(),
            GithubItemError::NotAuthenticated => {
                i18n::text(locale, &key("ghNotAuthenticated")).to_string()
            }
            GithubItemError::InvalidReference(reference) => {
                i18n::format(locale, &key("invalidReference"), &[("reference", reference)])
            }
            GithubItemError::NotFound(reference) => {
                i18n::format(locale, &key("itemNotFound"), &[("reference", reference)])
            }
            GithubItemError::Gh(detail) => i18n::format(locale, &key("ghFailed"), &[("detail", detail)]),
        }
    }
}

// Referência aceita: número (12, #12) ou link de issue/PR do GitHub. O tipo vem do link; número puro é ambíguo.
#[derive(Debug, PartialEq, Eq)]
pub struct ItemReference {
    pub target: String,
    pub kind: Option<GithubItemKind>,
}

pub fn parse_reference(raw: &str) -> Option<ItemReference> {
    let trimmed = raw.trim();
    let digits = trimmed.strip_prefix('#').unwrap_or(trimmed);
    if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
        return Some(ItemReference {
            target: digits.to_string(),
            kind: None,
        });
    }
    let path = trimmed.strip_prefix("https://github.com/")?;
    let mut segments = path.trim_end_matches('/').split('/');
    let (owner, repo, noun, number) = (
        segments.next()?,
        segments.next()?,
        segments.next()?,
        segments.next()?,
    );
    let kind = match noun {
        "issues" => GithubItemKind::Issue,
        "pull" => GithubItemKind::Pr,
        _ => return None,
    };
    let valid = !owner.is_empty()
        && !repo.is_empty()
        && !number.is_empty()
        && number.chars().all(|c| c.is_ascii_digit());
    valid.then(|| ItemReference {
        target: format!("https://github.com/{owner}/{repo}/{noun}/{number}"),
        kind: Some(kind),
    })
}

pub async fn list_github_items(
    project_dir: &Path,
    kind: GithubItemKind,
    search: Option<&str>,
    limit: Option<u32>,
) -> Result<Vec<GithubItem>, GithubItemError> {
    let gh = locate_gh()?;
    let limit = limit
        .unwrap_or(DEFAULT_LIST_LIMIT)
        .clamp(1, MAX_LIST_LIMIT)
        .to_string();
    let mut args = vec![
        kind.gh_noun(),
        "list",
        "--state",
        "open",
        "--limit",
        &limit,
        "--json",
        kind.fields(false),
    ];
    let search = search.map(str::trim).filter(|text| !text.is_empty());
    if let Some(search) = search {
        args.extend(["--search", search]);
    }
    let stdout = gh_json(&gh, project_dir, &args, "").await?;
    let items: Vec<GhItem> = parse_gh(&stdout)?;
    Ok(items.into_iter().map(|item| into_item(kind, item)).collect())
}

pub async fn fetch_github_item(
    project_dir: &Path,
    raw: &str,
) -> Result<GithubItem, GithubItemError> {
    let reference =
        parse_reference(raw).ok_or_else(|| GithubItemError::InvalidReference(raw.trim().to_string()))?;
    let gh = locate_gh()?;
    let kinds: &[GithubItemKind] = match reference.kind {
        Some(GithubItemKind::Issue) => &[GithubItemKind::Issue],
        Some(GithubItemKind::Pr) => &[GithubItemKind::Pr],
        None => &[GithubItemKind::Issue, GithubItemKind::Pr],
    };
    let mut last = GithubItemError::NotFound(raw.trim().to_string());
    for kind in kinds {
        let args = [
            kind.gh_noun(),
            "view",
            &reference.target,
            "--json",
            kind.fields(true),
        ];
        match gh_json(&gh, project_dir, &args, raw.trim()).await {
            Ok(stdout) => return parse_gh(&stdout).map(|item| into_item(*kind, item)),
            Err(error @ GithubItemError::NotFound(_)) => last = error,
            Err(error) => return Err(error),
        }
    }
    Err(last)
}

// false quando a issue já estava fechada (por exemplo, pelo merge do PR): nada é comentado nem alterado.
pub async fn close_issue_with_comment(
    project_dir: &Path,
    issue_url: &str,
    comment: &str,
) -> Result<bool, GithubItemError> {
    let gh = locate_gh()?;
    let view = gh_json(&gh, project_dir, &["issue", "view", issue_url, "--json", "state"], issue_url).await?;
    let current: GhIssueState = parse_gh(&view)?;
    if current.state != OPEN_STATE {
        return Ok(false);
    }
    gh_json(&gh, project_dir, &["issue", "comment", issue_url, "--body", comment], issue_url).await?;
    gh_json(&gh, project_dir, &["issue", "close", issue_url], issue_url).await?;
    Ok(true)
}

// Branch de PR é a do próprio PR; de issue, vokia/<número>-<título> para o card nascer com nome legível.
pub fn suggested_branch(kind: GithubItemKind, number: u64, title: &str, head: Option<&str>) -> String {
    if let (GithubItemKind::Pr, Some(head)) = (kind, head) {
        return head.to_string();
    }
    let mut slug = String::new();
    for c in title.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
        if slug.len() >= BRANCH_SLUG_MAX_CHARS {
            break;
        }
    }
    let slug = slug.trim_end_matches('-');
    if slug.is_empty() {
        format!("{BRANCH_PREFIX}{number}")
    } else {
        format!("{BRANCH_PREFIX}{number}-{slug}")
    }
}

fn into_item(kind: GithubItemKind, item: GhItem) -> GithubItem {
    let suggested_branch =
        suggested_branch(kind, item.number, &item.title, item.head_ref_name.as_deref());
    GithubItem {
        kind,
        number: item.number,
        title: item.title,
        url: item.url,
        state: item.state,
        labels: item.labels.into_iter().map(|label| label.name).collect(),
        author: item.author.map(|author| author.login),
        body: item.body.filter(|body| !body.trim().is_empty()),
        head_branch: item.head_ref_name,
        is_draft: item.is_draft,
        suggested_branch,
    }
}

pub fn gh_installed() -> bool {
    which::which(GH_PROGRAM).is_ok()
}

fn locate_gh() -> Result<PathBuf, GithubItemError> {
    which::which(GH_PROGRAM).map_err(|_| GithubItemError::GhNotInstalled)
}

// O gh descobre o repositório pelo remoto da pasta do projeto, por isso roda dentro dela.
async fn gh_json(
    gh: &Path,
    project_dir: &Path,
    args: &[&str],
    reference: &str,
) -> Result<Vec<u8>, GithubItemError> {
    let output = run(gh, args, Some(project_dir), Some(GH_TIMEOUT))
        .await
        .map_err(|error| match error {
            RunError::TimedOut => GithubItemError::Gh(format!("timeout {}s", GH_TIMEOUT.as_secs())),
            RunError::Spawn(error) => GithubItemError::Gh(error.to_string()),
        })?;
    if output.status.success() {
        return Ok(output.stdout);
    }
    let detail = tail(&output);
    if detail.contains(NOT_AUTHENTICATED_MARKER) {
        return Err(GithubItemError::NotAuthenticated);
    }
    if NOT_FOUND_MARKERS.iter().any(|marker| detail.contains(marker)) {
        return Err(GithubItemError::NotFound(reference.to_string()));
    }
    Err(GithubItemError::Gh(detail))
}

fn parse_gh<T: for<'de> Deserialize<'de>>(stdout: &[u8]) -> Result<T, GithubItemError> {
    serde_json::from_slice(stdout).map_err(|error| GithubItemError::Gh(error.to_string()))
}

#[cfg(test)]
#[path = "../../tests/github_items_tests.rs"]
mod tests;
