use std::fs;

use serde::Serialize;

use super::access::WorkspaceRoot;
use super::git_parse::{WorkspaceGitEntry, UNTRACKED};
use super::git_repo::GitRepo;

// Arquivo novo maior que isso é gerado ou binário: contar as linhas dele só atrasaria a consulta.
const MAX_UNTRACKED_BYTES: u64 = 512 * 1024;
const MAX_UNTRACKED_FILES: usize = 200;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorkspaceDiffTotals {
    pub additions: u64,
    pub deletions: u64,
}

impl WorkspaceDiffTotals {
    // Binários aparecem como `-` no numstat e não têm linhas.
    fn from_numstat(text: &str) -> Self {
        text.lines().fold(Self::default(), |mut totals, line| {
            let mut fields = line.split('\t');
            totals.additions += fields.next().and_then(|value| value.parse::<u64>().ok()).unwrap_or(0);
            totals.deletions += fields.next().and_then(|value| value.parse::<u64>().ok()).unwrap_or(0);
            totals
        })
    }
}

pub(super) async fn diff_totals(
    root: &WorkspaceRoot,
    git: &GitRepo,
    range: Option<&str>,
    entries: &[WorkspaceGitEntry],
) -> WorkspaceDiffTotals {
    let numstat = git.stdout(&["diff", "--numstat", range.unwrap_or("HEAD")]).await.unwrap_or_default();
    let mut totals = WorkspaceDiffTotals::from_numstat(&numstat);
    totals.additions += entries
        .iter()
        .filter(|entry| entry.status == UNTRACKED)
        .take(MAX_UNTRACKED_FILES)
        .map(|entry| untracked_lines(root, &entry.path))
        .sum::<u64>();
    totals
}

fn untracked_lines(root: &WorkspaceRoot, relative: &str) -> u64 {
    let Ok(path) = root.join(Some(relative)) else {
        return 0;
    };
    let small = fs::metadata(&path).is_ok_and(|meta| meta.is_file() && meta.len() <= MAX_UNTRACKED_BYTES);
    if !small {
        return 0;
    }
    fs::read_to_string(&path).map_or(0, |text| text.lines().count() as u64)
}
