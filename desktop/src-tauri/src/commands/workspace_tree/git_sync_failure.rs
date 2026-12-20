use crate::i18n::{self, Locale};

const DETAIL_MAX_LINES: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum SyncFailure {
    ProtectedBranch,
    Authentication,
    RepositoryNotFound,
    Rejected,
    Diverged,
    LocalChanges,
    NoUpstream,
    NoRemote,
    DetachedHead,
    Network,
    Other,
}

// A ordem importa: "unable to access ... 403" é autenticação, não rede, e um push protegido também aparece como "rejected".
const RULES: [(SyncFailure, &[&str]); 10] = [
    (SyncFailure::ProtectedBranch, &["protected branch", "gh006", "gh013", "push protection"]),
    (
        SyncFailure::Authentication,
        &[
            "authentication failed",
            "could not read username",
            "could not read password",
            "terminal prompts disabled",
            "permission denied (publickey)",
            "invalid username or password",
            "password authentication was removed",
            "returned error: 403",
            "permission to ",
        ],
    ),
    (SyncFailure::RepositoryNotFound, &["repository not found", "does not appear to be a git repository", "returned error: 404"]),
    (SyncFailure::NoUpstream, &["no tracking information", "has no upstream branch", "no upstream configured"]),
    (SyncFailure::NoRemote, &["no configured push destination", "no remote repository specified", "no such remote"]),
    (SyncFailure::DetachedHead, &["not currently on a branch", "head detached"]),
    (SyncFailure::Diverged, &["not possible to fast-forward", "divergent branches", "need to specify how to reconcile"]),
    (SyncFailure::LocalChanges, &["would be overwritten by merge", "commit your changes or stash them", "local changes to the following files"]),
    (SyncFailure::Rejected, &["non-fast-forward", "fetch first", "[rejected]", "updates were rejected"]),
    (
        SyncFailure::Network,
        &["could not resolve host", "unable to access", "failed to connect", "connection timed out", "connection refused", "network is unreachable", "connection reset", "early eof", "ssl"],
    ),
];

impl SyncFailure {
    pub(super) fn classify(stderr: &str) -> Self {
        let lowered = stderr.to_lowercase();
        RULES
            .iter()
            .find(|(_, needles)| needles.iter().any(|needle| lowered.contains(needle)))
            .map(|(failure, _)| *failure)
            .unwrap_or(Self::Other)
    }

    fn key(self) -> &'static str {
        match self {
            Self::ProtectedBranch => "commands.workspaceTree.sync.protectedBranch",
            Self::Authentication => "commands.workspaceTree.sync.authentication",
            Self::RepositoryNotFound => "commands.workspaceTree.sync.repositoryNotFound",
            Self::Rejected => "commands.workspaceTree.sync.rejected",
            Self::Diverged => "commands.workspaceTree.sync.diverged",
            Self::LocalChanges => "commands.workspaceTree.sync.localChanges",
            Self::NoUpstream => "commands.workspaceTree.sync.noUpstream",
            Self::NoRemote => "commands.workspaceTree.sync.noRemote",
            Self::DetachedHead => "commands.workspaceTree.sync.detachedHead",
            Self::Network => "commands.workspaceTree.sync.network",
            Self::Other => "commands.workspaceTree.sync.failed",
        }
    }

    // Explicação em linguagem comum primeiro; o texto cru do git vai embaixo para quem precisar investigar.
    pub(super) fn message(self, locale: Locale, action: &str, stderr: &str) -> String {
        let base = i18n::format(locale, self.key(), &[("action", action)]);
        let lines: Vec<&str> = stderr.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
        let detail = lines[lines.len().saturating_sub(DETAIL_MAX_LINES)..].join("\n");
        if detail.is_empty() {
            base
        } else {
            format!("{base}\n{detail}")
        }
    }
}
