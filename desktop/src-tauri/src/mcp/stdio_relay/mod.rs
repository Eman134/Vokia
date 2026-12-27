mod clients;
mod config;
mod guard;
mod manager;
mod process;
mod server;
mod state;

pub use config::{RelayEndpoint, StdioMcpServerConfig, VokiaMcpBridge};
pub use guard::RelaySessionGuard;
pub use manager::McpRelayManager;

#[cfg(test)]
#[path = "../../../tests/stdio_relay_tests.rs"]
mod tests;
