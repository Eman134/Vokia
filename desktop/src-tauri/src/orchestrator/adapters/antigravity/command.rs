use std::path::Path;

use tokio::process::Command;

use crate::claude::{base_command_for_provider, Access};
use crate::orchestrator::adapters::isolation::lock_antigravity;
use crate::permissions::ExecutionMode;

#[cfg_attr(not(test), allow(dead_code))] // usado só nos testes
pub(crate) fn build_command(
    program: &Path,
    user_args: &[String],
    role: &str,
    model: &str,
    access: Access<'_>,
    message: &str,
) -> Command {
    build_command_with_resume(program, user_args, role, model, access, message, None)
}

pub(super) fn build_stdin_content(
    role: &str,
    message: &str,
    resume_conversation: Option<&str>,
) -> String {
    if resume_conversation.is_some_and(|id| !id.trim().is_empty()) {
        message.to_string()
    } else {
        format!("{role}\n\n{message}")
    }
}

pub(crate) fn build_command_with_resume(
    program: &Path,
    user_args: &[String],
    _role: &str,
    model: &str,
    access: Access<'_>,
    _message: &str,
    resume_conversation: Option<&str>,
) -> Command {
    let mut command = base_command_for_provider(program, "antigravity");
    command.kill_on_drop(true);
    command.args(user_args);
    command.args([
        "--print",
        "",
        "--input-format",
        "stream-json",
        "--output-format",
        "stream-json",
        "--model",
        model,
        "--disable-slash-commands",
    ]);
    if let Some(conv_id) = resume_conversation.map(str::trim).filter(|s| !s.is_empty()) {
        command.args(["--conversation", conv_id]);
    }
    command.current_dir(access.working_dir());
    match access {
        Access::TextOnly => {
            command.args(["--sandbox", "--mode", "plan"]);
        }
        Access::Isolated => lock_antigravity(&mut command),
        Access::Project(project) => {
            command.arg("--add-dir").arg(project.dir);
            command.arg("--add-dir").arg(project.attachments);
            for extra_dir in project.extra_dirs {
                command.arg("--add-dir").arg(extra_dir);
            }
            match project.mode {
                ExecutionMode::Planning => {
                    command.args(["--sandbox", "--mode", "plan"]);
                }
                ExecutionMode::Manual => {
                    command.arg("--sandbox");
                }
                ExecutionMode::Auto => {
                    command.args(["--sandbox", "--mode", "accept-edits"]);
                }
                ExecutionMode::Bypass => {
                    command.arg("--dangerously-skip-permissions");
                }
            }
        }
    }
    command
}
