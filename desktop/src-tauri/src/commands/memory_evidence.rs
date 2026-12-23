use std::collections::HashSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::db::{Db, MemoryEvidence};

use super::learning::normalize_graph_path_for_project;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EvidenceStatus {
    Current,
    Changed,
    Missing,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MemoryEvidenceReport {
    pub memory_id: String,
    pub path: String,
    pub status: EvidenceStatus,
}

impl MemoryEvidenceReport {
    pub fn is_stale(&self) -> bool {
        self.status != EvidenceStatus::Current
    }
}

fn project_root(db: &Db, project_id: i64) -> Option<PathBuf> {
    let root = PathBuf::from(db.project(project_id).ok()?.path);
    root.is_dir().then_some(root)
}

fn content_hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn is_concrete_path(rel: &str) -> bool {
    !rel.contains('*')
}

// Guarda o hash do arquivo no momento em que o fato foi afirmado: é o que permite dizer depois se o código ainda o sustenta.
pub(crate) fn record_memory_evidence(
    db: &Db,
    project_id: i64,
    memory_id: &str,
    files: &[String],
    worktree: Option<&Path>,
    now_ms: i64,
) -> Result<(), String> {
    let Some(root) = project_root(db, project_id) else {
        return Ok(());
    };
    let root_str = root.to_string_lossy().to_string();
    for path in files
        .iter()
        .filter_map(|raw| normalize_graph_path_for_project(raw, Some(&root_str)))
    {
        if !is_concrete_path(&path) {
            continue;
        }
        let full = match worktree.map(|wt| wt.join(&path)).filter(|p| p.is_file()) {
            Some(wt_file) => wt_file,
            None => {
                let main_file = root.join(&path);
                if !main_file.is_file() {
                    continue;
                }
                main_file
            }
        };
        let bytes = std::fs::read(&full)
            .map_err(|e| format!("{}: {e}", full.display()))?;
        db.record_memory_evidence(
            project_id,
            &MemoryEvidence {
                memory_id: memory_id.to_string(),
                path,
                content_hash: content_hash(&bytes),
            },
            now_ms,
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn evidence_status(root: &Path, evidence: &MemoryEvidence) -> Option<EvidenceStatus> {
    match std::fs::read(root.join(&evidence.path)) {
        Ok(bytes) if content_hash(&bytes) == evidence.content_hash => Some(EvidenceStatus::Current),
        Ok(_) => Some(EvidenceStatus::Changed),
        Err(e) if e.kind() == ErrorKind::NotFound => Some(EvidenceStatus::Missing),
        // Sem leitura (permissão, arquivo travado) não há como afirmar nada: melhor calar que acusar mudança.
        Err(_) => None,
    }
}

pub(crate) fn memory_evidence_reports(
    db: &Db,
    project_id: i64,
    memory_ids: &HashSet<&str>,
) -> Vec<MemoryEvidenceReport> {
    if memory_ids.is_empty() {
        return Vec::new();
    }
    let Some(root) = project_root(db, project_id) else {
        return Vec::new();
    };
    db.list_memory_evidence(project_id)
        .unwrap_or_default()
        .into_iter()
        .filter(|evidence| memory_ids.contains(evidence.memory_id.as_str()))
        .filter_map(|evidence| {
            let status = evidence_status(&root, &evidence)?;
            Some(MemoryEvidenceReport {
                memory_id: evidence.memory_id,
                path: evidence.path,
                status,
            })
        })
        .collect()
}
