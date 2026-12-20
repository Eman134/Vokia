use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::db::Link;
use crate::i18n::Locale;

use super::github_items::{self, GithubItemError, GithubItemKind};
use super::linear::{self, CompleteOutcome, LinearError};

const GITHUB_HOST_PREFIX: &str = "https://github.com/";
const LINEAR_HOST_PREFIX: &str = "https://linear.app/";
const ISSUE_LINK_KIND: &str = "issue";
const ISSUE_LINK_ID_PREFIX: &str = "issue:";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum IssueProvider {
    Github,
    Linear,
}

impl IssueProvider {
    fn from_url(url: &str) -> Option<Self> {
        if url.starts_with(GITHUB_HOST_PREFIX) {
            Some(IssueProvider::Github)
        } else if url.starts_with(LINEAR_HOST_PREFIX) {
            Some(IssueProvider::Linear)
        } else {
            None
        }
    }
}

// key: número da issue no GitHub ("12") ou identificador do Linear ("ENG-123"); é o que identifica o card importado.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackerIssue {
    pub provider: IssueProvider,
    pub key: String,
    pub title: String,
    pub url: String,
    #[serde(default)]
    pub state: String,
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default)]
    pub body: Option<String>,
}

impl TrackerIssue {
    pub fn link_id(&self) -> String {
        format!("{ISSUE_LINK_ID_PREFIX}{}", self.key)
    }

    pub fn link_label(&self) -> String {
        match self.provider {
            IssueProvider::Github => format!("#{} {}", self.key, self.title),
            IssueProvider::Linear => format!("{} {}", self.key, self.title),
        }
    }

    pub fn link(&self) -> Link {
        Link {
            id: self.link_id(),
            label: self.link_label(),
            kind: Some(ISSUE_LINK_KIND.to_string()),
            url: Some(self.url.clone()),
        }
    }
}

// Issue ligada a um card: o elo é o link `issue` do card; o provedor sai do host da url.
#[derive(Debug, PartialEq, Eq)]
pub struct IssueRef {
    pub provider: IssueProvider,
    pub key: String,
    pub url: String,
}

impl IssueRef {
    pub fn from_link(link: &Link) -> Option<Self> {
        if link.kind.as_deref() != Some(ISSUE_LINK_KIND) {
            return None;
        }
        let url = link.url.as_deref()?.trim();
        let provider = IssueProvider::from_url(url)?;
        let key = link.id.strip_prefix(ISSUE_LINK_ID_PREFIX)?.trim();
        (!key.is_empty()).then(|| IssueRef {
            provider,
            key: key.to_string(),
            url: url.to_string(),
        })
    }

    // Linha que o GitHub e a integração do Linear reconhecem no PR para fechar a issue no merge.
    pub fn pr_closing_line(&self) -> String {
        match self.provider {
            IssueProvider::Github => format!("Closes {}", self.url),
            IssueProvider::Linear => format!("Fixes {}", self.key),
        }
    }
}

#[derive(Debug)]
pub enum TrackerError {
    Github(GithubItemError),
    Linear(LinearError),
}

impl TrackerError {
    pub fn localized(&self, locale: Locale) -> String {
        match self {
            TrackerError::Github(error) => error.localized(locale),
            TrackerError::Linear(error) => error.localized(locale),
        }
    }
}

impl From<GithubItemError> for TrackerError {
    fn from(error: GithubItemError) -> Self {
        TrackerError::Github(error)
    }
}

impl From<LinearError> for TrackerError {
    fn from(error: LinearError) -> Self {
        TrackerError::Linear(error)
    }
}

pub async fn list_open_issues(
    provider: IssueProvider,
    project_dir: &Path,
    linear_team_key: Option<&str>,
    search: Option<&str>,
    limit: Option<u32>,
) -> Result<Vec<TrackerIssue>, TrackerError> {
    match provider {
        IssueProvider::Github => {
            let items =
                github_items::list_github_items(project_dir, GithubItemKind::Issue, search, limit).await?;
            Ok(items
                .into_iter()
                .map(|item| TrackerIssue {
                    provider,
                    key: item.number.to_string(),
                    title: item.title,
                    url: item.url,
                    state: item.state,
                    labels: item.labels,
                    author: item.author,
                    body: item.body,
                })
                .collect())
        }
        IssueProvider::Linear => {
            let issues = linear::list_open_issues(linear_team_key, search).await?;
            Ok(issues
                .into_iter()
                .map(|issue| TrackerIssue {
                    provider,
                    labels: issue.label_names(),
                    author: issue.author(),
                    key: issue.identifier,
                    title: issue.title,
                    url: issue.url,
                    state: issue.state.name,
                    body: issue.description.filter(|text| !text.trim().is_empty()),
                })
                .collect())
        }
    }
}

// false quando a issue já estava concluída: nada é comentado nem alterado.
pub async fn close_with_comment(
    issue: &IssueRef,
    project_dir: &Path,
    comment: &str,
) -> Result<bool, TrackerError> {
    match issue.provider {
        IssueProvider::Github => Ok(github_items::close_issue_with_comment(project_dir, &issue.url, comment).await?),
        IssueProvider::Linear => {
            Ok(linear::complete_issue(&issue.key, comment).await? == CompleteOutcome::Completed)
        }
    }
}

#[cfg(test)]
#[path = "../../tests/issue_tracker_tests.rs"]
mod tests;
