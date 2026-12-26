use std::collections::HashSet;
use super::{compact_graph, GRAPH_COMPACT_TRIGGER_NODES};
use crate::commands::learning::{ContextGraphEdge, ContextGraphNode};

fn node(id: &str, kind: &str) -> ContextGraphNode {
    ContextGraphNode {
        id: id.to_string(),
        kind: kind.to_string(),
        label: id.to_string(),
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

fn edge(source: &str, target: &str) -> ContextGraphEdge {
    ContextGraphEdge {
        id: format!("{source}->{target}"),
        source: source.to_string(),
        target: target.to_string(),
        kind: "mentions".to_string(),
        label: None,
    }
}

fn files_graph(count: usize) -> (Vec<ContextGraphNode>, Vec<ContextGraphEdge>) {
    let mut nodes = vec![node("card:item-1", "card")];
    let mut edges = Vec::new();
    for index in 0..count {
        let id = format!("file:src/f{index}.rs");
        edges.push(edge("card:item-1", &id));
        nodes.push(node(&id, "file"));
    }
    (nodes, edges)
}

#[test]
fn small_graph_is_untouched() {
    let (nodes, edges) = files_graph(GRAPH_COMPACT_TRIGGER_NODES - 2);
    let (kept, kept_edges, compaction) = compact_graph(nodes.clone(), edges.clone(), &HashSet::new());
    assert_eq!(kept, nodes);
    assert_eq!(kept_edges, edges);
    assert!(compaction.groups.is_empty());
}

#[test]
fn only_far_nodes_are_grouped_and_nothing_is_lost() {
    let (mut nodes, mut edges) = files_graph(40);
    nodes.push(node("file:src/focus.rs", "file"));
    edges.push(edge("file:src/focus.rs", "file:src/f0.rs"));
    let mut risky = node("file:src/risky.rs", "file");
    risky.conflict_risk = true;
    nodes.push(risky);
    let focus: HashSet<String> = ["file:src/focus.rs".to_string()].into();
    let (kept, kept_edges, compaction) = compact_graph(nodes, edges, &focus);
    let ids: HashSet<&str> = kept.iter().map(|n| n.id.as_str()).collect();
    assert!(ids.contains("file:src/focus.rs"));
    assert!(ids.contains("file:src/f0.rs"), "vizinho do foco fica");
    assert!(ids.contains("file:src/risky.rs"), "risco de conflito fica");
    assert!(ids.contains("card:item-1"));
    assert!(ids.contains("cluster:file"));
    assert_eq!(compaction.groups.len(), 1);
    let members = compaction.groups[0].members.len();
    assert_eq!(kept.len() + members - 1, 43);
    assert_eq!(compaction.after_nodes, kept.len());
    assert!(kept_edges.iter().all(|e| e.source != e.target));
    assert!(kept_edges.iter().any(|e| e.target == "cluster:file"));
}
