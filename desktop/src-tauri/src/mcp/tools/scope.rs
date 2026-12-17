use super::names::{COORDINATION_TOOLS, SHELL, WORKER_COMMAND_DOMAINS};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolScope {
    Coordinator,
    Worker,
}

impl ToolScope {
    pub fn allows(self, name: &str) -> bool {
        self == ToolScope::Coordinator || !COORDINATION_TOOLS.contains(&name)
    }

    pub fn allows_command_domain(self, domain: &str) -> bool {
        self == ToolScope::Coordinator || WORKER_COMMAND_DOMAINS.contains(&domain)
    }
}

pub(crate) fn visible(name: &str, scope: ToolScope, shell: bool) -> bool {
    scope.allows(name) && (shell || name != SHELL)
}
