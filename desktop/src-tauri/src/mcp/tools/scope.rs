use super::names::{COORDINATION_TOOLS, SHELL};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolScope {
    Coordinator,
    Worker,
}

impl ToolScope {
    pub fn allows(self, name: &str) -> bool {
        self == ToolScope::Coordinator || !COORDINATION_TOOLS.contains(&name)
    }
}

pub(crate) fn visible(name: &str, scope: ToolScope, shell: bool) -> bool {
    scope.allows(name) && (shell || name != SHELL)
}
