use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};

static PR_STATUS_CACHE: LazyLock<Mutex<HashMap<(i64, String), PrStatusReport>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

pub(super) const CLOSED_SIGNATURE: &str = "closed";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PrState {
    Open,
    Merged,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CiStatus {
    None,
    Running,
    Passed,
    Failed,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrStatusReport {
    pub gh_available: bool,
    pub gh_authenticated: bool,
    pub gh_reason: Option<String>,
    pub pr_number: Option<u64>,
    pub pr_url: Option<String>,
    pub pr_state: Option<PrState>,
    #[serde(skip)]
    pub(super) head_sha: String,
    pub ci_status: CiStatus,
    pub ci_summary: Option<String>,
    pub has_conflicts: bool,
    pub review_comments_count: usize,
}

impl PrStatusReport {
    // `gh` ausente ou sem login: não há PR para consultar.
    pub(super) fn gh_unavailable(
        available: bool,
        authenticated: bool,
        reason: Option<String>,
    ) -> Self {
        Self {
            gh_available: available,
            gh_authenticated: authenticated,
            gh_reason: reason,
            pr_number: None,
            pr_url: None,
            pr_state: None,
            head_sha: String::new(),
            ci_status: CiStatus::None,
            ci_summary: None,
            has_conflicts: false,
            review_comments_count: 0,
        }
    }

    // PR recém-criado: o CI ainda não reportou nada, então conta como em execução.
    pub(super) fn just_opened(pr_number: Option<u64>, pr_url: String) -> Self {
        Self {
            pr_number,
            pr_url: Some(pr_url),
            pr_state: Some(PrState::Open),
            ci_status: CiStatus::Running,
            ..Self::gh_unavailable(true, true, None)
        }
    }

    pub(super) fn needs_fix(&self) -> bool {
        self.ci_status == CiStatus::Failed || self.has_conflicts
    }

    // Situação que pede reação. A mesma situação no mesmo commit só reage uma vez; os nomes dos checks ficam de fora
    // porque a lista cresce enquanto o CI termina.
    pub(super) fn reaction_signature(&self) -> Option<String> {
        match self.pr_state {
            Some(PrState::Merged) => None,
            Some(PrState::Closed) => Some(CLOSED_SIGNATURE.to_string()),
            _ if self.needs_fix() => Some(format!(
                "fix:{}:ci={}:conflict={}",
                self.head_sha,
                self.ci_status == CiStatus::Failed,
                self.has_conflicts
            )),
            _ => None,
        }
    }

    pub(super) fn remember(&self, project_id: i64, item_id: &str) {
        if let Ok(mut cache) = PR_STATUS_CACHE.lock() {
            cache.insert((project_id, item_id.to_string()), self.clone());
        }
    }

    pub(super) fn cached(project_id: i64, item_id: &str) -> Option<Self> {
        PR_STATUS_CACHE
            .lock()
            .ok()?
            .get(&(project_id, item_id.to_string()))
            .cloned()
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardGitStatus {
    pub branch: Option<String>,
    pub additions: u32,
    pub deletions: u32,
    pub has_worktree: bool,
    pub pr_number: Option<u64>,
    pub pr_url: Option<String>,
    pub pr_state: Option<PrState>,
    pub ci_status: CiStatus,
}
