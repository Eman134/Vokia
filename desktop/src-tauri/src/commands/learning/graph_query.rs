use std::collections::{HashMap, HashSet};

use tauri::{AppHandle, Manager};

use crate::db::{
    Db, DbState, ProjectMemory,
};
use crate::i18n::{self, Locale};

use super::args::MemoryGraphQueryArgs;
use super::compact_context::{MAX_COMPACT_DECISIONS, MAX_COMPACT_FILES, MAX_COMPACT_KEYWORDS, MAX_COMPACT_MEMORIES};
use super::context_graph::{build_context_graph_with_focus, memory_graph_detail_of};
use super::graph_nodes::is_vokia_tool_node;
use super::graph_model::{CONFIDENCE_ASSERTED, CONFIDENCE_INFERRED, ContextGraphEdge, ContextGraphNode, EdgeKey, MemoryGraphQueryResult, QueryIntent};
use super::super::graph_compact::{compact_graph, matching_node_ids, GraphCompaction};
use super::super::memory_evidence::{
    memory_evidence_reports, EvidenceStatus, MemoryEvidenceReport,
};

pub(super) fn extract_domain_keywords(text: &str, max: usize) -> Vec<String> {
    const STOPWORDS: &[&str] = &[
        "para", "como", "com", "sem", "uma", "uns", "umas", "que", "por", "mais", "menos",
        "sobre", "entre", "após", "antes", "quando", "onde", "qual", "quais", "esse", "essa",
        "isso", "isto", "este", "esta", "aqui", "ali", "tudo", "nada", "cada", "deve", "devem",
        "pode", "podem", "fazer", "feito", "sendo", "será", "foram", "tem", "ter", "tinha",
        "this", "that", "with", "from", "into", "when", "where", "should", "must", "will",
        "the", "and", "for", "are", "was", "were", "have", "has", "not", "but", "use",
    ];
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-') {
        let kw = raw.trim_matches(|c: char| c == '-' || c == '_').to_lowercase();
        if kw.chars().count() < 4 || kw.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        if STOPWORDS.contains(&kw.as_str()) {
            continue;
        }
        if seen.insert(kw.clone()) {
            out.push(kw);
            if out.len() >= max {
                break;
            }
        }
    }
    out
}
pub(super) const MAX_QUERY_LIMIT: usize = 50;
pub(super) const DEFAULT_QUERY_LIMIT: usize = 12;
// O segundo salto só segue arestas afirmadas ou reforçadas e nunca atravessa palavra-chave, senão um hub puxa meio grafo.
pub(super) const HOP2_MIN_STRENGTH: f64 = CONFIDENCE_ASSERTED;
pub(super) const MAX_HOP2_NODES: usize = 16;

pub(crate) fn stale_evidence_note(locale: Locale, memory_id: &str, evidence: &[MemoryEvidenceReport]) -> Option<String> {
    let items: Vec<String> = evidence
        .iter()
        .filter(|report| report.memory_id == memory_id && report.is_stale())
        .map(|report| {
            let status_key = match report.status {
                EvidenceStatus::Missing => "memoryGraph.evidence.missing",
                _ => "memoryGraph.evidence.changed",
            };
            format!("{}: {}", report.path, i18n::text(locale, status_key))
        })
        .collect();
    (!items.is_empty()).then(|| items.join(", "))
}

pub(super) fn summarize_query_subgraph(
    locale: Locale,
    memories: &[ProjectMemory],
    nodes: &[ContextGraphNode],
    evidence: &[MemoryEvidenceReport],
) -> (Vec<String>, Vec<String>, String) {
    let decisions: Vec<String> = nodes
        .iter()
        .filter(|n| n.kind == "decision")
        .map(|n| n.subtitle.clone().unwrap_or_else(|| n.label.clone()))
        .take(MAX_COMPACT_DECISIONS)
        .collect();
    let keywords: Vec<String> = nodes
        .iter()
        .filter(|n| n.kind == "keyword")
        .map(|n| n.label.clone())
        .take(MAX_COMPACT_KEYWORDS)
        .collect();
    let section = |key: &str, items: String| i18n::format(locale, key, &[("items", &items)]);
    let mut parts = Vec::new();
    if !decisions.is_empty() {
        parts.push(section("memoryGraph.compact.decisions", decisions.join(" | ")));
    }
    if !keywords.is_empty() {
        parts.push(section("memoryGraph.compact.keywords", keywords.join(", ")));
    }
    if !memories.is_empty() {
        let mems: Vec<String> = memories
            .iter()
            .take(MAX_COMPACT_MEMORIES)
            .map(|m| match stale_evidence_note(locale, &m.id, evidence) {
                Some(items) => format!(
                    "{} ({})",
                    m.fact,
                    i18n::format(locale, "memoryGraph.compact.staleEvidence", &[("items", &items)])
                ),
                None => m.fact.clone(),
            })
            .collect();
        parts.push(section("memoryGraph.compact.memories", mems.join(" | ")));
    }
    let files: Vec<&str> = nodes
        .iter()
        .filter(|n| n.kind == "file")
        .map(|n| n.path.as_deref().unwrap_or(n.label.as_str()))
        .take(MAX_COMPACT_FILES)
        .collect();
    if !files.is_empty() {
        parts.push(section("memoryGraph.compact.files", files.join(", ")));
    }
    (decisions, keywords, parts.join("\n"))
}

pub(super) fn stored_edge_strengths(db: &Db, project_id: i64) -> HashMap<EdgeKey, f64> {
    db.list_memory_edges(project_id)
        .unwrap_or_default()
        .into_iter()
        .map(|edge| {
            let strength = edge.strength();
            ((edge.source_node, edge.target_node, edge.relation), strength)
        })
        .collect()
}

pub(super) fn subgraph_node_ids(
    edges: &[ContextGraphEdge],
    seeds: &HashSet<String>,
    intent: QueryIntent,
    strengths: &HashMap<EdgeKey, f64>,
) -> HashSet<String> {
    let admitted: Vec<(&ContextGraphEdge, f64)> = edges
        .iter()
        .filter(|edge| intent.admits(&edge.kind))
        .map(|edge| {
            let key = (edge.source.clone(), edge.target.clone(), edge.kind.clone());
            (edge, strengths.get(&key).copied().unwrap_or(CONFIDENCE_INFERRED))
        })
        .collect();
    let mut hop1 = seeds.clone();
    for (edge, _) in &admitted {
        if seeds.contains(&edge.source) {
            hop1.insert(edge.target.clone());
        }
        if seeds.contains(&edge.target) {
            hop1.insert(edge.source.clone());
        }
    }
    let mut hop2: HashMap<String, f64> = HashMap::new();
    for (edge, strength) in &admitted {
        if *strength < HOP2_MIN_STRENGTH {
            continue;
        }
        for (from, to) in [(&edge.source, &edge.target), (&edge.target, &edge.source)] {
            if hop1.contains(from) && !seeds.contains(from) && !from.starts_with("keyword:") && !hop1.contains(to) {
                let best = hop2.entry(to.clone()).or_insert(0.0);
                *best = best.max(*strength);
            }
        }
    }
    let mut ranked_hop2: Vec<(String, f64)> = hop2.into_iter().collect();
    ranked_hop2.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    hop1.extend(ranked_hop2.into_iter().take(MAX_HOP2_NODES).map(|(id, _)| id));
    hop1
}

fn query_mentions_vokia_tools(query: &str) -> bool {
    let lower = query.to_ascii_lowercase();
    ["vokia-tool", "vokia tool", "vokia-cli", "app_command", "mcp", "ferramenta", "comando"]
        .iter()
        .any(|needle| lower.contains(needle))
}

pub(crate) fn query_memory_graph(
    db: &Db,
    project_id: i64,
    query: &str,
    limit: usize,
    intent: QueryIntent,
) -> Result<MemoryGraphQueryResult, String> {
    let locale = i18n::locale_from_db(db);
    let cap = limit.clamp(1, MAX_QUERY_LIMIT);
    let memories = db
        .search_project_memories(project_id, query, cap)
        .map_err(|e| e.to_string())?;
    let memory_ids: HashSet<&str> = memories.iter().map(|m| m.id.as_str()).collect();
    let evidence = memory_evidence_reports(db, project_id, &memory_ids);
    let include_vokia_tools = query_mentions_vokia_tools(query);
    let graph = build_context_graph_with_focus(db, project_id, &memories, include_vokia_tools)?;
    let needle = query.trim().to_lowercase();
    if needle.is_empty() {
        let (decisions, keywords, compact_context) =
            summarize_query_subgraph(locale, &memories, &graph.nodes, &evidence);
        return Ok(MemoryGraphQueryResult {
            memories,
            decisions,
            keywords,
            compact_context,
            nodes: graph.nodes,
            edges: graph.edges,
            optimizations: graph.optimizations,
            compaction: GraphCompaction::default(),
            evidence,
        });
    }
    let mut seeds = matching_node_ids(&graph.nodes, &needle);
    seeds.extend(memories.iter().map(|m| format!("memory:{}", m.id)));
    let strengths = stored_edge_strengths(db, project_id);
    let included = subgraph_node_ids(&graph.edges, &seeds, intent, &strengths);
    let nodes: Vec<ContextGraphNode> = graph
        .nodes
        .into_iter()
        .filter(|n| included.contains(&n.id))
        .collect();
    let edges = graph
        .edges
        .into_iter()
        .filter(|e| intent.admits(&e.kind) && included.contains(&e.source) && included.contains(&e.target))
        .collect();
    let (decisions, keywords, compact_context) =
        summarize_query_subgraph(locale, &memories, &nodes, &evidence);
    Ok(MemoryGraphQueryResult {
        memories,
        decisions,
        keywords,
        compact_context,
        nodes,
        edges,
        optimizations: graph.optimizations,
        compaction: GraphCompaction::default(),
        evidence,
    })
}

pub(crate) fn memory_graph_query_exec(
    app: &AppHandle,
    args: MemoryGraphQueryArgs,
) -> Result<MemoryGraphQueryResult, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let detail = memory_graph_detail_of(db);
    let effective_limit = match detail.as_str() {
        "minimal" => args.limit.unwrap_or(6).min(6),
        "detailed" => args.limit.unwrap_or(28).max(20),
        _ => args.limit.unwrap_or(DEFAULT_QUERY_LIMIT),
    };
    let result = query_memory_graph(
        db,
        args.project_id,
        &args.query,
        effective_limit,
        args.intent,
    )?;
    let node_ids: Vec<String> = result
        .nodes
        .iter()
        .filter(|node| !is_vokia_tool_node(&node.id))
        .map(|node| node.id.clone())
        .collect();
    let _ = db.record_context_usage(args.project_id, &node_ids, chrono::Utc::now().timestamp_millis());
    let should_compact = match detail.as_str() {
        "minimal" => true,
        "detailed" => false,
        _ => args.compact,
    };
    if !should_compact {
        return Ok(result);
    }
    let focus = matching_node_ids(&result.nodes, &args.query);
    let (nodes, edges, compaction) = compact_graph(result.nodes, result.edges, &focus);
    Ok(MemoryGraphQueryResult {
        nodes,
        edges,
        compaction,
        ..result
    })
}
