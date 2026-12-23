use std::collections::{HashMap, HashSet};

use tauri::{AppHandle, Manager};

use crate::commands::graph_compact::{compact_graph, GraphCompaction};
use crate::commands::memory_evidence::memory_evidence_reports;
use crate::db::{ArtifactSummary, BacklogItem, Db, DbState, MemoryEdge, ProjectMemory};

use super::args::GetContextGraphArgs;
use super::file_touches::{FileTouch, MAX_ARTIFACT_NODES, MAX_FILE_NODES, MAX_WORK_STEPS_SCAN, artifact_mentions_file, collect_file_touches, file_display_label, is_active_card_column, push_edge_unique};
use super::graph_model::{ContextGraph, ContextGraphEdge, ContextGraphNode, EdgeKey, REL_ARTIFACT_LINK, REL_CONFLICT_RISK, REL_HAS_KEYWORD, REL_TASK_PATH};
use super::graph_nodes::append_default_vokia_tools;
use super::graph_optimizations::{ConflictFile, OptimizationInputs};
use super::graph_query::extract_domain_keywords;

pub(super) fn memory_graph_detail_of(db: &crate::db::Db) -> String {
    db.load_settings()
        .ok()
        .and_then(|s| s.get(crate::db::SETTING_MEMORY_GRAPH_DETAIL).cloned())
        .unwrap_or_else(|| "balanced".to_string())
}

pub(crate) fn get_context_graph_exec(
    app: &AppHandle,
    args: GetContextGraphArgs,
) -> Result<ContextGraph, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let graph = build_context_graph(db, args.project_id)?;
    let detail = memory_graph_detail_of(db);
    let should_compact = match detail.as_str() {
        "minimal" => true,
        "detailed" => false,
        _ => args.compact,
    };
    if !should_compact {
        return Ok(graph);
    }
    let focus: HashSet<String> = graph
        .nodes
        .iter()
        .filter(|node| node.kind == "card" && is_active_card_column(node.status.as_deref()))
        .map(|node| node.id.clone())
        .collect();
    let (nodes, edges, compaction) = compact_graph(graph.nodes, graph.edges, &focus);
    Ok(ContextGraph {
        nodes,
        edges,
        compaction,
        ..graph
    })
}

/// Monta o grafo de contexto do projeto a partir de cards ativos, passos recentes e artefatos.
pub(crate) fn build_context_graph(db: &Db, project_id: i64) -> Result<ContextGraph, String> {
    build_context_graph_with_focus(db, project_id, &[], true)
}

pub(super) const MAX_RECENT_MEMORY_NODES: usize = 24;
const MAX_KEYWORD_NODES: usize = 12;
const MEMORY_KEYWORDS: usize = 4;
const CARD_OR_ARTIFACT_KEYWORDS: usize = 3;

// `focus` entra além das memórias recentes: sem isso um fato antigo e relevante nunca vira nó consultável.
// `include_vokia_tools` evita poluir consultas de domínio dos agentes com os 31 nós sintéticos de ferramentas.
pub(super) fn build_context_graph_with_focus(
    db: &Db,
    project_id: i64,
    focus: &[ProjectMemory],
    include_vokia_tools: bool,
) -> Result<ContextGraph, String> {
    let backlog = db.list_backlog(project_id).map_err(|e| e.to_string())?;
    let project_root = db.project(project_id).ok().map(|p| p.path);
    let (work_steps, _) = db
        .list_history_work_steps(project_id, None, None, MAX_WORK_STEPS_SCAN, 0)
        .map_err(|e| e.to_string())?;
    let artifacts = db
        .list_artifact_summaries(project_id)
        .map_err(|e| e.to_string())?;
    let artifacts = &artifacts[..artifacts.len().min(MAX_ARTIFACT_NODES)];

    let active_cards: Vec<&BacklogItem> = backlog
        .items
        .iter()
        .filter(|item| is_active_card_column(item.column.as_deref()))
        .collect();
    let active_card_ids: HashSet<&str> = active_cards.iter().map(|c| c.id.as_str()).collect();
    let ranked_files = rank_files(collect_file_touches(
        &work_steps,
        &active_cards,
        project_root.as_deref(),
    ));

    let mut graph = ContextGraphBuilder::default();
    graph.add_cards(&active_cards);
    graph.add_files(&ranked_files, &active_card_ids);
    graph.add_artifacts(artifacts, &ranked_files, &active_card_ids);
    let optimizations = OptimizationInputs {
        conflict_files: &graph.conflict_files,
        card_to_files: &graph.card_to_files,
        active_card_ids: &active_card_ids,
        ranked_paths: ranked_files.iter().map(|(path, _)| path).collect(),
        linked_file_ids: &graph.linked_file_ids,
    }
    .suggest();

    let memories = db.list_project_memories(project_id).unwrap_or_default();
    let mut active_memories: Vec<&ProjectMemory> = memories
        .iter()
        .filter(|m| m.is_active())
        .take(MAX_RECENT_MEMORY_NODES)
        .collect();
    for mem in focus {
        if !active_memories.iter().any(|m| m.id == mem.id) {
            active_memories.push(mem);
        }
    }
    graph.add_keywords(&active_memories, &active_cards, artifacts);
    if let Ok(stored) = db.list_memory_edges(project_id) {
        graph.add_stored_edges(stored, &memories);
    }

    if include_vokia_tools {
        let lang = db
            .load_settings()
            .ok()
            .and_then(|s| s.get("app_language").cloned())
            .unwrap_or_else(|| "pt-BR".to_string());
        append_default_vokia_tools(&mut graph.nodes, &mut graph.edges, &mut graph.seen_edges, &lang);
    }

    let memory_ids: HashSet<&str> = graph
        .nodes
        .iter()
        .filter_map(|n| n.id.strip_prefix("memory:"))
        .collect();
    let evidence = memory_evidence_reports(db, project_id, &memory_ids);

    Ok(ContextGraph {
        project_id,
        nodes: graph.nodes,
        edges: graph.edges,
        optimizations,
        compaction: GraphCompaction::default(),
        evidence,
    })
}

fn rank_files(touches: impl IntoIterator<Item = (String, FileTouch)>) -> Vec<(String, FileTouch)> {
    let mut ranked: Vec<(String, FileTouch)> = touches.into_iter().collect();
    ranked.sort_by(|(pa, ta), (pb, tb)| {
        is_conflict_risk(tb).cmp(&is_conflict_risk(ta))
            .then_with(|| ta.recency_rank.cmp(&tb.recency_rank))
            .then_with(|| pa.cmp(pb))
    });
    ranked.truncate(MAX_FILE_NODES);
    ranked
}

fn is_conflict_risk(touch: &FileTouch) -> bool {
    touch.card_ids.len() >= 2 || touch.agents.len() >= 2
}

#[derive(Default)]
struct ContextGraphBuilder {
    nodes: Vec<ContextGraphNode>,
    edges: Vec<ContextGraphEdge>,
    seen_edges: HashSet<EdgeKey>,
    card_to_files: HashMap<String, Vec<String>>,
    conflict_files: Vec<ConflictFile>,
    linked_file_ids: HashSet<String>,
}

impl ContextGraphBuilder {
    fn edge(&mut self, source: &str, target: &str, kind: &str, label: Option<String>) {
        push_edge_unique(&mut self.edges, &mut self.seen_edges, source, target, kind, label);
    }

    fn add_cards(&mut self, cards: &[&BacklogItem]) {
        self.nodes.extend(cards.iter().map(|card| ContextGraphNode::card(card)));
    }

    fn add_files(&mut self, ranked_files: &[(String, FileTouch)], active_card_ids: &HashSet<&str>) {
        for (path, touch) in ranked_files {
            let conflict_risk = is_conflict_risk(touch);
            let file_node_id = format!("file:{path}");
            let agents: Vec<String> = touch.agents.iter().cloned().collect();
            let card_ids: Vec<String> = touch.card_ids.iter().cloned().collect();
            self.nodes.push(ContextGraphNode::touched_file(path, agents.clone(), card_ids.clone(), conflict_risk));

            let edge_kind = if conflict_risk { REL_CONFLICT_RISK } else { REL_TASK_PATH };
            for cid in &card_ids {
                self.card_to_files.entry(cid.clone()).or_default().push(path.clone());
                if active_card_ids.contains(cid.as_str()) {
                    self.edge(&format!("card:{cid}"), &file_node_id, edge_kind, Some(cid.clone()));
                }
            }
            if conflict_risk {
                self.conflict_files.push(ConflictFile { path: path.clone(), agents, card_ids });
            }
        }
    }

    fn add_artifacts(&mut self, artifacts: &[ArtifactSummary], ranked_files: &[(String, FileTouch)], active_card_ids: &HashSet<&str>) {
        for art in artifacts {
            let node = ContextGraphNode::artifact(art);
            let art_node_id = node.id.clone();
            self.nodes.push(node);
            if let Some(item_id) = art.item_id.as_deref() {
                if active_card_ids.contains(item_id) {
                    self.edge(&art_node_id, &format!("card:{item_id}"), REL_ARTIFACT_LINK, None);
                }
                let card_files = self.card_to_files.get(item_id).cloned().unwrap_or_default();
                for path in card_files {
                    self.link_artifact_file(&art_node_id, &path);
                }
            }
            for (path, _) in ranked_files {
                if artifact_mentions_file(art, path, &file_display_label(path)) {
                    self.link_artifact_file(&art_node_id, path);
                }
            }
        }
    }

    fn link_artifact_file(&mut self, art_node_id: &str, path: &str) {
        let file_node_id = format!("file:{path}");
        self.edge(art_node_id, &file_node_id, REL_ARTIFACT_LINK, None);
        self.linked_file_ids.insert(file_node_id);
    }

    fn add_keywords(&mut self, memories: &[&ProjectMemory], cards: &[&BacklogItem], artifacts: &[ArtifactSummary]) {
        let mut keyword_sources: HashMap<String, Vec<String>> = HashMap::new();
        let mut tag = |node_id: &str, text: &str, max: usize| {
            for kw in extract_domain_keywords(text, max) {
                keyword_sources.entry(kw).or_default().push(node_id.to_string());
            }
        };
        for mem in memories {
            let node = ContextGraphNode::memory(mem);
            tag(&node.id, &mem.fact, MEMORY_KEYWORDS);
            self.nodes.push(node);
        }
        for card in cards {
            tag(&format!("card:{}", card.id), &card.title, CARD_OR_ARTIFACT_KEYWORDS);
        }
        for art in artifacts {
            tag(&format!("artifact:{}", art.id), &format!("{} {}", art.title, art.summary), CARD_OR_ARTIFACT_KEYWORDS);
        }

        let mut ranked: Vec<(String, Vec<String>)> = keyword_sources.into_iter().collect();
        ranked.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.cmp(&b.0)));
        for (kw, sources) in ranked.into_iter().take(MAX_KEYWORD_NODES) {
            let kw_node_id = format!("keyword:{kw}");
            let subtitle = format!("Palavra-chave conectando {} item(ns)", sources.len());
            self.nodes.push(ContextGraphNode::keyword(kw_node_id.clone(), kw, subtitle));
            for src in sources {
                self.edge(&src, &kw_node_id, REL_HAS_KEYWORD, None);
            }
        }
    }

    fn add_stored_edges(&mut self, stored: Vec<MemoryEdge>, memories: &[ProjectMemory]) {
        let mut existing: HashSet<String> = self.nodes.iter().map(|n| n.id.clone()).collect();
        let active_by_node: HashMap<String, &ProjectMemory> = memories
            .iter()
            .filter(|m| m.is_active())
            .map(|m| (format!("memory:{}", m.id), m))
            .collect();
        for edge in stored {
            // Arquivos e memórias ligados a um nó já presente entram também, para a relação afirmada não sumir do grafo.
            for (endpoint, other) in [(&edge.target_node, &edge.source_node), (&edge.source_node, &edge.target_node)] {
                if existing.contains(endpoint) || !existing.contains(other) {
                    continue;
                }
                let node = match endpoint.strip_prefix("file:") {
                    Some(path) => Some(ContextGraphNode::bare_file(path)),
                    None => active_by_node.get(endpoint).map(|mem| ContextGraphNode::memory(mem)),
                };
                if let Some(node) = node {
                    existing.insert(node.id.clone());
                    self.nodes.push(node);
                }
            }
            if let Some(kw) = edge.target_node.strip_prefix("keyword:") {
                if existing.insert(edge.target_node.clone()) {
                    self.nodes.push(ContextGraphNode::keyword(
                        edge.target_node.clone(),
                        kw.to_string(),
                        "Palavra-chave registrada".to_string(),
                    ));
                }
            }
            if existing.contains(&edge.source_node) && existing.contains(&edge.target_node) {
                self.edge(&edge.source_node, &edge.target_node, &edge.relation, Some(edge.relation.clone()));
            }
        }
    }
}
