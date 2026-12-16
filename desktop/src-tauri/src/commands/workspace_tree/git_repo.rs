use std::path::{Path, PathBuf};
use std::process::Output;

use crate::claude::base_command;
use crate::i18n::{self, Locale};

pub(super) struct GitRepo {
    git: PathBuf,
    root: String,
    locale: Locale,
}

impl GitRepo {
    pub(super) fn locate(root: &Path, locale: Locale) -> Option<Self> {
        let git = which::which("git").ok()?;
        Some(Self { git, root: root.to_string_lossy().into_owned(), locale })
    }

    pub(super) async fn output(&self, args: &[&str]) -> Result<Output, String> {
        base_command(&self.git)
            .args(["-C", &self.root])
            .args(args)
            .output()
            .await
            .map_err(|error| error.to_string())
    }

    pub(super) async fn stdout(&self, args: &[&str]) -> Option<String> {
        let out = self.output(args).await.ok().filter(|out| out.status.success())?;
        Some(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    pub(super) async fn trimmed(&self, args: &[&str]) -> Option<String> {
        self.stdout(args).await.map(|text| text.trim().to_string()).filter(|text| !text.is_empty())
    }

    pub(super) async fn run_checked(&self, args: &[&str]) -> Result<Output, String> {
        let out = self.output(args).await?;
        if out.status.success() {
            return Ok(out);
        }
        Err(self.failure_message(&out, args.first().copied().unwrap_or_default()))
    }

    fn failure_message(&self, out: &Output, command: &str) -> String {
        [&out.stderr, &out.stdout]
            .into_iter()
            .map(|bytes| trimmed_text(bytes))
            .find(|text| !text.is_empty())
            .unwrap_or_else(|| {
                i18n::format(self.locale, "commands.workspaceTree.gitCommandFailed", &[("command", command)])
            })
    }
}

pub(super) fn trimmed_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
}
