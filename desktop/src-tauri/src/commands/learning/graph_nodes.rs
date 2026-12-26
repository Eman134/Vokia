use std::collections::HashSet;

use crate::db::{ArtifactSummary, BacklogItem, ProjectMemory};

use super::file_touches::{file_display_label, push_edge_unique};
use super::graph_model::{ContextGraphEdge, ContextGraphNode, EdgeKey, REL_HAS_KEYWORD};

pub(super) const MEMORY_LABEL_MAX_CHARS: usize = 54;
const VOKIA_TOOLS_HUB_ID: &str = "keyword:vokia-tools";
const VOKIA_TOOL_NODE_PREFIX: &str = "vokia-tool:";
const VOKIA_TOOLS_WING: &str = "vokia-tools";
const VOKIA_TOOLS_ROOM: &str = "instructions";
const DEFAULT_STATUS: &str = "default";

impl ContextGraphNode {
    fn new(id: String, kind: &str, label: String) -> Self {
        Self {
            id,
            kind: kind.to_string(),
            label,
            subtitle: None,
            path: None,
            status: None,
            artifact_kind: None,
            card_id: None,
            agents: Vec::new(),
            card_ids: Vec::new(),
            conflict_risk: false,
            wing: None,
            room: None,
            superseded: false,
        }
    }

    pub(super) fn card(card: &BacklogItem) -> Self {
        Self {
            subtitle: Some(card.title.clone()),
            status: card.column.clone(),
            card_id: Some(card.id.clone()),
            agents: if card.who.trim().is_empty() {
                Vec::new()
            } else {
                vec![card.who.clone()]
            },
            card_ids: vec![card.id.clone()],
            ..Self::new(format!("card:{}", card.id), "card", card.id.clone())
        }
    }

    pub(super) fn touched_file(path: &str, agents: Vec<String>, card_ids: Vec<String>, conflict_risk: bool) -> Self {
        Self {
            card_id: card_ids.first().cloned(),
            agents,
            card_ids,
            conflict_risk,
            ..Self::bare_file(path)
        }
    }

    pub(super) fn bare_file(path: &str) -> Self {
        Self {
            subtitle: Some(path.to_string()),
            path: Some(path.to_string()),
            ..Self::new(format!("file:{path}"), "file", file_display_label(path))
        }
    }

    pub(super) fn artifact(art: &ArtifactSummary) -> Self {
        Self {
            subtitle: if art.summary.trim().is_empty() {
                None
            } else {
                Some(art.summary.clone())
            },
            artifact_kind: Some(art.kind.clone()),
            card_id: art.item_id.clone(),
            agents: art.author.clone().into_iter().collect(),
            card_ids: art.item_id.clone().into_iter().collect(),
            ..Self::new(format!("artifact:{}", art.id), "artifact", art.title.clone())
        }
    }

    pub(super) fn keyword(id: String, label: String, subtitle: String) -> Self {
        Self {
            subtitle: Some(subtitle),
            ..Self::new(id, "keyword", label)
        }
    }

    pub(super) fn memory(mem: &ProjectMemory) -> Self {
        let is_decision = matches!(
            mem.source.to_ascii_lowercase().as_str(),
            "decisao" | "decisão" | "arquitetura"
        );
        let kind = if is_decision { "decision" } else { "memory" };
        let label: String = if mem.fact.chars().count() > MEMORY_LABEL_MAX_CHARS {
            let clipped: String = mem.fact.chars().take(MEMORY_LABEL_MAX_CHARS - 1).collect();
            format!("{clipped}…")
        } else {
            mem.fact.clone()
        };
        let wing_room = match (mem.wing.as_deref(), mem.room.as_deref()) {
            (Some(w), Some(r)) => format!("{w} · {r}"),
            (Some(w), None) => w.to_string(),
            _ => mem.source.clone(),
        };
        Self {
            subtitle: Some(format!("{wing_room} — {}", mem.fact)),
            status: Some(mem.source.clone()),
            agents: mem.author.clone().into_iter().collect(),
            wing: mem.wing.clone(),
            room: mem.room.clone(),
            superseded: !mem.is_active(),
            ..Self::new(format!("memory:{}", mem.id), kind, label)
        }
    }

    fn vokia_tool(id: String, kind: &str, label: String, subtitle: String) -> Self {
        Self {
            subtitle: Some(subtitle),
            status: Some(DEFAULT_STATUS.to_string()),
            wing: Some(VOKIA_TOOLS_WING.to_string()),
            room: Some(VOKIA_TOOLS_ROOM.to_string()),
            ..Self::new(id, kind, label)
        }
    }
}

pub(super) fn is_vokia_tool_node(id: &str) -> bool {
    id == VOKIA_TOOLS_HUB_ID || id.starts_with(VOKIA_TOOL_NODE_PREFIX)
}

pub(super) fn append_default_vokia_tools(
    nodes: &mut Vec<ContextGraphNode>,
    edges: &mut Vec<ContextGraphEdge>,
    seen_edges: &mut HashSet<EdgeKey>,
    lang: &str,
) {
    let is_en = lang.to_ascii_lowercase().starts_with("en");
    if !nodes.iter().any(|n| n.id == VOKIA_TOOLS_HUB_ID) {
        let subtitle = if is_en {
            "Built-in Vokia tools and default instructions"
        } else {
            "Ferramentas nativas e instruções padrão do Vokia"
        };
        nodes.push(ContextGraphNode::vokia_tool(
            VOKIA_TOOLS_HUB_ID.to_string(),
            "keyword",
            "Vokia Tools".to_string(),
            subtitle.to_string(),
        ));
    }

    // Catálogo real do MCP: cada ferramenta vira um nó com a descrição publicada, sem lista paralela para desatualizar.
    for definition in crate::mcp::tools::definitions(crate::i18n::resolve_locale(Some(lang))) {
        let (Some(name), Some(description)) = (definition["name"].as_str(), definition["description"].as_str()) else {
            continue;
        };
        let id = format!("{VOKIA_TOOL_NODE_PREFIX}{name}");
        if !nodes.iter().any(|n| n.id == id) {
            nodes.push(ContextGraphNode::vokia_tool(
                id.clone(),
                "memory",
                name.to_string(),
                description.to_string(),
            ));
        }
        push_edge_unique(edges, seen_edges, &id, VOKIA_TOOLS_HUB_ID, REL_HAS_KEYWORD, None);
    }
}
