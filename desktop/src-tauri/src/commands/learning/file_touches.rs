use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::db::{
    ArtifactSummary, BacklogItem, TurnWorkStepsRecord,
};

use super::graph_model::ContextGraphEdge;

pub(super) const MAX_WORK_STEPS_SCAN: usize = 80;
pub(super) const MAX_FILE_NODES: usize = 16;
pub(super) const MAX_ARTIFACT_NODES: usize = 10;

#[derive(Default)]
pub(super) struct FileTouch {
    pub(super) agents: BTreeSet<String>,
    pub(super) card_ids: BTreeSet<String>,
    pub(super) recency_rank: usize,
}

const ACTION_PREFIXES: [&str; 5] = ["create ", "edit ", "delete ", "read ", "write "];
const IGNORED_TEMP_SEGMENTS: [&str; 2] = [".vokia/temp/", "/.vokia/temp/"];

pub(crate) fn normalize_graph_path_for_project(
    raw: &str,
    project_root: Option<&str>,
) -> Option<String> {
    let mut cleaned = raw.trim();
    for prefix in ACTION_PREFIXES {
        if let Some(rest) = cleaned.strip_prefix(prefix) {
            cleaned = rest.trim();
            break;
        }
    }
    let mut normalized = cleaned.replace('\\', "/");
    if let Some(rel) = strip_worktree_prefix(&normalized) {
        normalized = rel.to_string();
    } else if let Some(root) = project_root {
        let root_norm = root.trim().replace('\\', "/");
        let root_trimmed = root_norm.trim_end_matches('/');
        if !root_trimmed.is_empty() {
            if let Some(rel) = strip_prefix_case_aware(&normalized, root_trimmed) {
                normalized = rel.to_string();
            }
        }
    }
    let trimmed = normalized
        .trim()
        .trim_start_matches("./")
        .trim_start_matches('/')
        .trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if IGNORED_TEMP_SEGMENTS.iter().any(|seg| lower.contains(seg)) {
        return None;
    }
    Some(trimmed.to_string())
}

fn strip_worktree_prefix(path: &str) -> Option<&str> {
    let lower = path.to_ascii_lowercase();
    let marker = "/temp/worktrees/";
    let idx = lower.find(marker)?;
    let after = &path[idx + marker.len()..];
    // Layout: <project_id>/<card_id>/<relative_path>
    let (_, after_pid) = after.split_once('/')?;
    let (_, rel) = after_pid.split_once('/')?;
    (!rel.trim().is_empty()).then_some(rel)
}

fn strip_prefix_case_aware<'a>(path: &'a str, root: &str) -> Option<&'a str> {
    if cfg!(windows) {
        let path_lower = path.to_ascii_lowercase();
        let root_lower = root.to_ascii_lowercase();
        if path_lower.starts_with(&root_lower) {
            let rest = &path[root.len()..];
            if rest.is_empty() || rest.starts_with('/') {
                return Some(rest.trim_start_matches('/'));
            }
        }
        None
    } else {
        path.strip_prefix(root)
            .filter(|rest| rest.is_empty() || rest.starts_with('/'))
            .map(|rest| rest.trim_start_matches('/'))
    }
}

pub(super) fn file_display_label(path: &str) -> String {
    let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
    match parts.as_slice() {
        [] => path.to_string(),
        [single] => (*single).to_string(),
        [.., parent, file] if *parent == "api" || *parent == "src" || *parent == "db" => {
            format!("{parent}/{file}")
        }
        [.., file] => (*file).to_string(),
    }
}

pub(super) fn extract_files_from_work_step_block(
    block: &str,
    project_root: Option<&str>,
) -> Vec<String> {
    let mut files = Vec::new();
    for line in block.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("files (") {
            continue;
        }
        let Some((_, rest)) = trimmed.split_once("):") else {
            continue;
        };
        for entry in rest.split(',') {
            if let Some(path) = normalize_graph_path_for_project(entry, project_root) {
                files.push(path);
            }
        }
    }
    files
}

pub(super) fn is_active_card_column(column: Option<&str>) -> bool {
    matches!(column, Some("In progress") | Some("In review"))
}

pub(super) fn record_file_touch(
    map: &mut BTreeMap<String, FileTouch>,
    path: String,
    agent: Option<&str>,
    card_id: Option<&str>,
    rank: usize,
) {
    let entry = map.entry(path).or_insert_with(|| FileTouch {
        recency_rank: rank,
        ..FileTouch::default()
    });
    entry.recency_rank = entry.recency_rank.min(rank);
    if let Some(a) = agent.map(str::trim).filter(|s| !s.is_empty()) {
        entry.agents.insert(a.to_string());
    }
    if let Some(c) = card_id.map(str::trim).filter(|s| !s.is_empty()) {
        entry.card_ids.insert(c.to_string());
    }
}

pub(super) fn collect_file_touches(
    work_steps: &[TurnWorkStepsRecord],
    active_cards: &[&BacklogItem],
    project_root: Option<&str>,
) -> BTreeMap<String, FileTouch> {
    let mut touches = BTreeMap::new();
    for (idx, step) in work_steps.iter().enumerate() {
        for path in extract_files_from_work_step_block(&step.block, project_root) {
            record_file_touch(
                &mut touches,
                path,
                Some(step.agent.as_str()),
                step.card_id.as_deref(),
                idx,
            );
        }
    }
    let base_rank = work_steps.len();
    for (idx, card) in active_cards.iter().enumerate() {
        for micro in &card.micro {
            let agent = if micro.who.trim().is_empty() {
                card.who.as_str()
            } else {
                micro.who.as_str()
            };
            for raw_file in &micro.script.files {
                if let Some(path) = normalize_graph_path_for_project(raw_file, project_root) {
                    record_file_touch(
                        &mut touches,
                        path,
                        Some(agent),
                        Some(card.id.as_str()),
                        base_rank + idx,
                    );
                }
            }
        }
    }
    touches
}

pub(super) fn artifact_mentions_file(artifact: &ArtifactSummary, file_path: &str, file_label: &str) -> bool {
    let needle_full = file_path.to_ascii_lowercase();
    let needle_label = file_label.to_ascii_lowercase();
    let needle_base = file_path
        .rsplit('/')
        .next()
        .unwrap_or(file_path)
        .to_ascii_lowercase();
    if needle_base.len() < 4 {
        return false;
    }
    let haystack = format!(
        "{} {} {}",
        artifact.title.to_ascii_lowercase(),
        artifact.summary.to_ascii_lowercase(),
        artifact.tags.join(" ").to_ascii_lowercase()
    );
    haystack.contains(&needle_full)
        || haystack.contains(&needle_label)
        || haystack.contains(&needle_base)
}

pub(super) fn push_edge_unique(
    edges: &mut Vec<ContextGraphEdge>,
    seen: &mut HashSet<(String, String, String)>,
    source: &str,
    target: &str,
    kind: &str,
    label: Option<String>,
) {
    let key = (source.to_string(), target.to_string(), kind.to_string());
    if !seen.insert(key) {
        return;
    }
    let idx = edges.len() + 1;
    edges.push(ContextGraphEdge {
        id: format!("edge-{idx}"),
        source: source.to_string(),
        target: target.to_string(),
        kind: kind.to_string(),
        label,
    });
}
