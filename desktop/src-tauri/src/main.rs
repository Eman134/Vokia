// Sem isso o executável release abre uma janela de console junto com a do app no Windows.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod agents;
mod app;
mod attachments;
mod awake;
mod claude;
mod commands;
mod console_log;
mod db;
mod decision;
mod diagnostics;
mod events;
mod firecrawl;
mod i18n;
mod line_reader;
mod mcp;
mod orchestration;
mod orchestrator;
mod permissions;
mod plan_proposal;
mod projects;
mod provider_auth;
mod provider_env;
mod providers;
mod pty;
mod reader;
mod roles;
mod session_key;
mod shell;
mod shell_runner;
mod silent_process;
mod state;
mod steering;
mod task;
#[cfg(test)]
#[path = "../tests/test_dirs.rs"]
mod test_dirs;
mod tls;
mod tool_limits;
mod usage;
mod whisper;

fn main() {
    #[cfg(not(windows))]
    provider_auth::extend_search_path();
    app::run();
}
