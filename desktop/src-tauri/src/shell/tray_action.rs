use serde::{Deserialize, Serialize};

pub(super) const PAGE_CONVERSATIONS: &str = "conversas";
pub(super) const PAGE_WORK: &str = "work-hub";
pub(super) const PAGE_BACKLOG: &str = "backlog";
pub(super) const PAGE_TERMINALS: &str = "terminais";
pub(super) const PAGE_SETTINGS: &str = "config";
pub(super) const PAGE_INBOX: &str = "inbox";

/// O id de cada item do menu é a própria ação serializada, repassada ao frontend no clique.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub(super) enum TrayAction {
    Open,
    Quit,
    Page { page: String },
    Project { project_id: i64 },
    Thread { project_id: i64, item_id: String },
    Awake { mode: String, minutes: Option<u32> },
}

impl TrayAction {
    pub(super) fn page(page: &str) -> Self {
        Self::Page { page: page.to_string() }
    }

    pub(super) fn awake(mode: &str, minutes: Option<u32>) -> Self {
        Self::Awake { mode: mode.to_string(), minutes }
    }

    pub(super) fn menu_id(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub(super) fn from_menu_id(id: &str) -> Option<Self> {
        serde_json::from_str(id).ok()
    }
}
