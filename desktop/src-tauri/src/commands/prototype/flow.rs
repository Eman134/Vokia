use std::collections::{HashMap, HashSet};

use crate::db::DESIGN_FRAME_ID;
use crate::i18n::{format, Locale};

use super::lint::{attr_value, scan_tags, MAX_REPORTED_TAGS};
use super::model::PrototypeDocument;

const GO_TO_ATTR: &str = "data-go-to";

fn go_to_targets(html: &str) -> Vec<String> {
    scan_tags(html)
        .iter()
        .filter(|tag| !tag.closing)
        .filter_map(|tag| attr_value(&tag.attrs, GO_TO_ATTR).map(str::to_string))
        .collect()
}

fn listed(ids: &[&str]) -> String {
    ids.iter().take(MAX_REPORTED_TAGS).map(|id| format!("#{id}")).collect::<Vec<_>>().join(", ")
}

// Navegação entre telas lida de `data-go-to`, a mesma regra do canvas: o frame de design não é tela e não entra no grafo.
pub(super) fn flow_warnings(locale: Locale, proto: &PrototypeDocument) -> Vec<String> {
    let screens: Vec<_> = proto.frames.iter().filter(|frame| frame.id != DESIGN_FRAME_ID).collect();
    let [entry, _, ..] = screens.as_slice() else { return Vec::new() };
    let known: HashSet<&str> = screens.iter().map(|frame| frame.id.as_str()).collect();
    let edges: HashMap<&str, Vec<String>> = screens
        .iter()
        .map(|frame| {
            let targets = go_to_targets(frame.html.as_deref().unwrap_or_default());
            (frame.id.as_str(), targets.into_iter().filter(|to| known.contains(to.as_str()) && *to != frame.id).collect())
        })
        .collect();
    let mut reached: HashSet<&str> = HashSet::from([entry.id.as_str()]);
    let mut pending = vec![entry.id.as_str()];
    while let Some(current) = pending.pop() {
        for next in edges[current].iter().filter(|next| reached.insert(next.as_str())) {
            pending.push(next.as_str());
        }
    }
    let unreachable: Vec<&str> = screens.iter().map(|frame| frame.id.as_str()).filter(|id| !reached.contains(id)).collect();
    let dead_ends: Vec<&str> = screens.iter().map(|frame| frame.id.as_str()).filter(|id| edges[id].is_empty()).collect();
    let mut warnings = Vec::new();
    if !unreachable.is_empty() {
        warnings.push(format(locale, "prototype.flow.unreachable", &[("entry", &entry.id), ("frames", &listed(&unreachable))]));
    }
    if !dead_ends.is_empty() {
        warnings.push(format(locale, "prototype.flow.deadEnd", &[("frames", &listed(&dead_ends))]));
    }
    warnings
}
