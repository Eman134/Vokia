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
#[path = "../../tests/graph_compact_tests.rs"]
mod tests;
