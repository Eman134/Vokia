use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use super::learning::{ContextGraphEdge, ContextGraphNode};

pub const GRAPH_COMPACT_TRIGGER_NODES: usize = 24;
const KEEP_PER_KIND: usize = 6;
const MIN_CLUSTER_SIZE: usize = 3;
pub const CLUSTER_KIND: &str = "cluster";
const COMPACTABLE_KINDS: [&str; 5] = ["file", "keyword", "memory", "decision", "artifact"];

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CompactedGroup {
    pub id: String,
    pub kind: String,
    pub members: Vec<ContextGraphNode>,
}

// Nada se apaga: cada grupo guarda os nós que ele substituiu, e a interface mostra tudo de novo quando pedido.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphCompaction {
    pub groups: Vec<CompactedGroup>,
    pub before_nodes: usize,
    pub after_nodes: usize,
}

pub fn matching_node_ids(nodes: &[ContextGraphNode], query: &str) -> HashSet<String> {
    let needle = query.trim().to_lowercase();
    let terms: Vec<&str> = needle.split_whitespace().collect();
    if terms.is_empty() {
        return HashSet::new();
    }
    nodes
        .iter()
        .filter(|node| {
            let haystack = format!(
                "{} {} {}",
                node.id,
                node.label,
                node.subtitle.as_deref().unwrap_or("")
            )
            .to_lowercase();
            terms.iter().any(|term| haystack.contains(term))
        })
        .map(|node| node.id.clone())
        .collect()
}

fn neighbors_of(focus: &HashSet<String>, edges: &[ContextGraphEdge]) -> HashSet<String> {
    let mut reached = focus.clone();
    for edge in edges {
        if focus.contains(&edge.source) {
            reached.insert(edge.target.clone());
        }
        if focus.contains(&edge.target) {
            reached.insert(edge.source.clone());
        }
    }
    reached
}

fn degree_of(edges: &[ContextGraphEdge]) -> HashMap<&str, usize> {
    let mut degree: HashMap<&str, usize> = HashMap::new();
    for edge in edges {
        *degree.entry(edge.source.as_str()).or_default() += 1;
        *degree.entry(edge.target.as_str()).or_default() += 1;
    }
    degree
}

fn cluster_node(kind: &str, members: &[ContextGraphNode]) -> ContextGraphNode {
    let agents: BTreeSet<String> = members.iter().flat_map(|node| node.agents.clone()).collect();
    let card_ids: BTreeSet<String> = members.iter().flat_map(|node| node.card_ids.clone()).collect();
    ContextGraphNode {
        id: format!("{CLUSTER_KIND}:{kind}"),
        kind: CLUSTER_KIND.to_string(),
        label: members.len().to_string(),
        subtitle: Some(kind.to_string()),
        path: None,
        status: None,
        artifact_kind: None,
        card_id: None,
        agents: agents.into_iter().collect(),
        card_ids: card_ids.into_iter().collect(),
        conflict_risk: false,
        wing: None,
        room: None,
        superseded: false,
    }
}

// Só os nós-alvo são agrupados: o foco, seus vizinhos diretos, nós com risco de conflito e os mais conectados de cada tipo ficam como estão.
// Abaixo do gatilho de tamanho nada muda.
pub fn compact_graph(
    nodes: Vec<ContextGraphNode>,
    edges: Vec<ContextGraphEdge>,
    focus: &HashSet<String>,
) -> (Vec<ContextGraphNode>, Vec<ContextGraphEdge>, GraphCompaction) {
    let before_nodes = nodes.len();
    if before_nodes <= GRAPH_COMPACT_TRIGGER_NODES {
        let compaction = GraphCompaction {
            groups: Vec::new(),
            before_nodes,
            after_nodes: before_nodes,
        };
        return (nodes, edges, compaction);
    }
    let protected = neighbors_of(focus, &edges);
    let degree = degree_of(&edges);
    let mut targets_by_kind: HashMap<&str, Vec<&ContextGraphNode>> = HashMap::new();
    for node in &nodes {
        let compactable = COMPACTABLE_KINDS.contains(&node.kind.as_str())
            && !protected.contains(&node.id)
            && !node.conflict_risk;
        if compactable {
            targets_by_kind.entry(node.kind.as_str()).or_default().push(node);
        }
    }
    let mut replaced: HashMap<String, String> = HashMap::new();
    let mut groups = Vec::new();
    let mut clusters = Vec::new();
    let mut kinds: Vec<&str> = targets_by_kind.keys().copied().collect();
    kinds.sort_unstable();
    for kind in kinds {
        let mut candidates = targets_by_kind.remove(kind).unwrap_or_default();
        candidates.sort_by_key(|node| {
            (
                !node.superseded,
                std::cmp::Reverse(degree.get(node.id.as_str()).copied().unwrap_or(0)),
            )
        });
        let targets: Vec<ContextGraphNode> = candidates.into_iter().skip(KEEP_PER_KIND).cloned().collect();
        if targets.len() < MIN_CLUSTER_SIZE {
            continue;
        }
        let cluster = cluster_node(kind, &targets);
        for node in &targets {
            replaced.insert(node.id.clone(), cluster.id.clone());
        }
        groups.push(CompactedGroup {
            id: cluster.id.clone(),
            kind: kind.to_string(),
            members: targets,
        });
        clusters.push(cluster);
    }
    let mut kept: Vec<ContextGraphNode> = nodes
        .into_iter()
        .filter(|node| !replaced.contains_key(&node.id))
        .collect();
    kept.extend(clusters);
    let mut seen = HashSet::new();
    let remapped: Vec<ContextGraphEdge> = edges
        .into_iter()
        .filter_map(|edge| {
            let source = replaced.get(&edge.source).cloned().unwrap_or(edge.source);
            let target = replaced.get(&edge.target).cloned().unwrap_or(edge.target);
            if source == target || !seen.insert((source.clone(), target.clone(), edge.kind.clone())) {
                return None;
            }
            Some(ContextGraphEdge {
                id: format!("compact:{source}->{target}:{}", edge.kind),
                source,
                target,
                ..edge
            })
        })
        .collect();
    let compaction = GraphCompaction {
        groups,
        before_nodes,
        after_nodes: kept.len(),
    };
    (kept, remapped, compaction)
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
