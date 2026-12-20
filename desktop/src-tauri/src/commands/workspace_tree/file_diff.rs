use super::access::WorkspaceRoot;
use super::git_parse::{diff_range, parse_porcelain_z, parse_unified_diff, WorkspaceDiffLine, MODIFIED, UNTRACKED};

pub(super) type FileDiff = (Option<String>, Vec<WorkspaceDiffLine>);

// Arquivo novo não tem diff no git; o conteúdo inteiro vira linhas adicionadas.
pub(super) async fn read_file_diff(root: &WorkspaceRoot, relative_path: &str, content: &str) -> FileDiff {
    let Some(git) = root.git() else {
        return (None, Vec::new());
    };
    // Status e diff são independentes: rodam juntos para o arquivo abrir com o custo do mais lento, não da soma.
    let status_args = ["status", "--porcelain=v1", "-z", "--", relative_path];
    let diff_args = ["diff", "--no-color", "-U3", "HEAD", "--", relative_path];
    let (status_out, head_diff) = tokio::join!(git.stdout(&status_args), git.stdout(&diff_args));
    let file_status = status_out
        .and_then(|out| parse_porcelain_z(out.as_bytes()).into_iter().next())
        .map(|entry| entry.status);
    if file_status.as_deref() == Some(UNTRACKED) {
        return (file_status, WorkspaceDiffLine::whole_file_added(content));
    }
    let raw_diff = match head_diff {
        Some(raw) => raw,
        None => git.stdout(&["diff", "--no-color", "-U3", "--", relative_path]).await.unwrap_or_default(),
    };
    (file_status, parse_unified_diff(&raw_diff))
}

pub(super) async fn read_ref_diff(
    root: &WorkspaceRoot,
    relative_path: &str,
    base_ref: Option<&str>,
    target_ref: Option<&str>,
) -> FileDiff {
    let Some(git) = root.git() else {
        return (None, Vec::new());
    };
    let range = diff_range(base_ref, target_ref).unwrap_or_else(|| "HEAD".to_string());
    let raw_diff = git
        .stdout(&["diff", "--no-color", "-U3", &range, "--", relative_path])
        .await
        .unwrap_or_default();
    (Some(MODIFIED.to_string()), parse_unified_diff(&raw_diff))
}
