use crate::pty::session_resume::{resolve_driver, PtySessionDriver};

use super::config::ProviderConfig;
use super::{antigravity, claude, codex, gemini_cli, generic, opencode};

pub(super) const REGISTERED_PTY_DRIVERS: [&dyn PtySessionDriver; 5] = [
    &claude::CLAUDE_PTY_DRIVER,
    &codex::CODEX_PTY_DRIVER,
    &opencode::OPENCODE_PTY_DRIVER,
    &antigravity::ANTIGRAVITY_PTY_DRIVER,
    &gemini_cli::GEMINI_CLI_PTY_DRIVER,
];

pub fn pty_drivers() -> &'static [&'static dyn PtySessionDriver] {
    &REGISTERED_PTY_DRIVERS
}

pub fn generic_pty_driver() -> &'static dyn PtySessionDriver {
    &generic::GENERIC_PTY_DRIVER
}

pub fn pty_driver_for(provider: &ProviderConfig, program: &str) -> &'static dyn PtySessionDriver {
    resolve_driver(
        pty_drivers(),
        generic_pty_driver(),
        &provider.id,
        provider.protocol,
        program,
    )
}
