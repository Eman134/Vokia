use crate::claude::{ToolActivity, ToolCategory, ToolDetail, ToolStatus, TurnActivity};
use crate::i18n::Locale;

use super::block::{fit_steps, FormattedWorkSteps};
use super::step::{FileChange, FileChangeKind, WorkStep};
use super::MAX_TURN_WORK_STEPS_CHARS;

const APP_SERVER: &str = "vokia";
const WEB_SERVER: &str = "web";

#[derive(Clone, Debug, Default)]
pub struct WorkStepCollector {
    pub(super) steps: Vec<String>,
}

impl WorkStepCollector {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn len(&self) -> usize {
        self.steps.len()
    }

    pub fn record(&mut self, step: WorkStep) {
        if let Some(rendered) = step.render() {
            self.steps.push(rendered);
        }
    }

    pub fn record_command(&mut self, command: &str, exit_code: Option<i32>, status: &str, output: Option<&str>) {
        self.record(WorkStep::Command {
            command: command.to_string(),
            exit_code,
            status: status.to_string(),
            output_tail: output.map(str::to_string),
        });
    }

    pub fn record_files(&mut self, status: &str, changes: &[FileChange]) {
        self.record(WorkStep::Files { status: status.to_string(), changes: changes.to_vec() });
    }

    pub fn record_tool(&mut self, server: Option<&str>, name: &str, args: Option<&str>, status: &str) {
        self.record(WorkStep::Tool {
            server: server.map(str::to_string),
            name: name.to_string(),
            args: args.map(str::to_string),
            status: status.to_string(),
        });
    }

    pub fn record_web_search(&mut self, query: &str) {
        self.record(WorkStep::WebSearch { query: query.to_string() });
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn record_note(&mut self, text: &str) {
        self.record(WorkStep::Note { text: text.to_string() });
    }

    // Reasoning cru (`thinking_text` / `thinking_ms`) e leituras puras ficam de fora: só entra o que mudou algo.
    pub fn from_turn_activity(activity: &TurnActivity) -> Self {
        let mut sweep = ActivitySweep::default();
        for tool in &activity.tools {
            sweep.visit(tool);
        }
        sweep.finish()
    }

    // Bloco `[work steps] ... [end work steps]` com teto rígido de 4.000 chars; os passos antigos saem primeiro.
    pub fn format(&self, locale: Locale) -> Option<FormattedWorkSteps> {
        if self.steps.is_empty() {
            return None;
        }
        let (block, omitted_count) = fit_steps(locale, &self.steps, 0, MAX_TURN_WORK_STEPS_CHARS);
        Some(FormattedWorkSteps { block, step_count: self.steps.len(), omitted_count })
    }
}

// Edições seguidas com o mesmo status viram uma única linha `files (...)`.
#[derive(Default)]
struct ActivitySweep {
    collector: WorkStepCollector,
    pending_files: Option<(&'static str, Vec<FileChange>)>,
}

impl ActivitySweep {
    fn visit(&mut self, tool: &ToolActivity) {
        let status = status_label(tool.status);
        match tool.category {
            ToolCategory::Edit => self.edit(tool, status),
            ToolCategory::Read | ToolCategory::List | ToolCategory::Search => {}
            ToolCategory::Command => {
                self.flush_files();
                let cmd = tool.target.trim();
                if !cmd.is_empty() {
                    self.collector.record_command(cmd, tool.exit_code, status, tool.result.as_deref());
                }
            }
            ToolCategory::Mcp => {
                self.flush_files();
                let (server, name) = split_mcp_tool_name(&tool.name);
                self.collector.record_tool(server.as_deref(), &name, tool.args.as_deref(), status);
            }
            ToolCategory::App => {
                self.flush_files();
                self.collector.record_tool(Some(APP_SERVER), app_command_name(tool), tool.args.as_deref(), status);
            }
            ToolCategory::Web => {
                self.flush_files();
                self.web(tool, status);
            }
            ToolCategory::Plan | ToolCategory::Agent | ToolCategory::Other => {
                self.flush_files();
                if !tool.name.trim().is_empty() {
                    self.collector.record_tool(None, &tool.name, None, status);
                }
            }
        }
    }

    fn edit(&mut self, tool: &ToolActivity, status: &'static str) {
        let path = tool.target.trim();
        if path.is_empty() {
            return;
        }
        let change = FileChange { kind: FileChangeKind::infer(tool), path: path.to_string() };
        match &mut self.pending_files {
            Some((current, changes)) if *current == status => {
                if !changes.contains(&change) {
                    changes.push(change);
                }
            }
            _ => {
                self.flush_files();
                self.pending_files = Some((status, vec![change]));
            }
        }
    }

    fn web(&mut self, tool: &ToolActivity, status: &str) {
        if !tool.name.to_ascii_lowercase().contains("search") {
            self.collector.record_tool(Some(WEB_SERVER), &tool.name, None, status);
            return;
        }
        let query = tool.target.trim();
        if !query.is_empty() {
            self.collector.record_web_search(query);
        }
    }

    fn flush_files(&mut self) {
        if let Some((status, changes)) = self.pending_files.take() {
            if !changes.is_empty() {
                self.collector.record_files(status, &changes);
            }
        }
    }

    fn finish(mut self) -> WorkStepCollector {
        self.flush_files();
        self.collector
    }
}

fn app_command_name(tool: &ToolActivity) -> &str {
    match &tool.detail {
        Some(ToolDetail::AppCommand { command, .. }) if !command.trim().is_empty() => command.as_str(),
        _ if !tool.target.trim().is_empty() => tool.target.as_str(),
        _ => tool.name.as_str(),
    }
}

fn status_label(status: ToolStatus) -> &'static str {
    match status {
        ToolStatus::Ok => "ok",
        ToolStatus::Failed => "failed",
        ToolStatus::Running => "running",
    }
}

// Aceita `mcp__servidor__ferramenta`, `mcp_servidor_ferramenta` e `servidor/ferramenta`.
fn split_mcp_tool_name(raw: &str) -> (Option<String>, String) {
    let candidates = [
        raw.strip_prefix("mcp__").and_then(|rest| rest.split_once("__")),
        raw.strip_prefix("mcp_").and_then(|rest| rest.split_once('_')),
        raw.split_once('/'),
    ];
    candidates
        .into_iter()
        .flatten()
        .find(|(server, name)| !server.is_empty() && !name.is_empty())
        .map(|(server, name)| (Some(server.to_string()), name.to_string()))
        .unwrap_or_else(|| (None, raw.to_string()))
}
