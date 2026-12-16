use std::collections::{HashMap, HashSet};

use super::graph_model::ContextGraphOptimization;

const MAX_CONFLICT_SUGGESTIONS: usize = 2;
const MAX_UNLINKED_FILES_LISTED: usize = 4;

pub(super) struct ConflictFile {
    pub(super) path: String,
    pub(super) agents: Vec<String>,
    pub(super) card_ids: Vec<String>,
}

pub(super) struct OptimizationInputs<'a> {
    pub(super) conflict_files: &'a [ConflictFile],
    pub(super) card_to_files: &'a HashMap<String, Vec<String>>,
    pub(super) active_card_ids: &'a HashSet<&'a str>,
    pub(super) ranked_paths: Vec<&'a String>,
    pub(super) linked_file_ids: &'a HashSet<String>,
}

impl OptimizationInputs<'_> {
    pub(super) fn suggest(&self) -> Vec<ContextGraphOptimization> {
        let mut optimizations = self.conflicts();
        optimizations.extend(self.smallest_context());
        optimizations.extend(self.unlinked_artifacts());
        optimizations.extend(self.merge_order());
        optimizations
    }

    fn conflicts(&self) -> Vec<ContextGraphOptimization> {
        self.conflict_files
            .iter()
            .take(MAX_CONFLICT_SUGGESTIONS)
            .enumerate()
            .map(|(idx, conflict)| {
                let who = if conflict.agents.is_empty() {
                    "Múltiplos fluxos".to_string()
                } else {
                    conflict.agents.join(" e ")
                };
                let cards_text = if conflict.card_ids.is_empty() {
                    "as tarefas ativas".to_string()
                } else {
                    conflict.card_ids.join(" e ")
                };
                let path = &conflict.path;
                ContextGraphOptimization {
                    id: format!("opt-conflict-{}", idx + 1),
                    kind: "conflict".to_string(),
                    badge: "conflito".to_string(),
                    message: format!(
                        "{who} tocam {path} em {cards_text}. Coordenar as alterações evita retrabalho."
                    ),
                    files: vec![path.clone()],
                    card_ids: conflict.card_ids.clone(),
                }
            })
            .collect()
    }

    fn smallest_context(&self) -> Option<ContextGraphOptimization> {
        let (card_id, files) = self
            .card_to_files
            .iter()
            .filter(|(cid, files)| self.active_card_ids.contains(cid.as_str()) && !files.is_empty())
            .max_by_key(|(_, files)| files.len())?;
        let count = files.len();
        Some(ContextGraphOptimization {
            id: "opt-context-1".to_string(),
            kind: "context".to_string(),
            badge: "contexto".to_string(),
            message: format!(
                "Para {card_id} bastam {count} arquivo(s) do caminho marcado, sem carregar o repositório inteiro."
            ),
            files: files.clone(),
            card_ids: vec![card_id.clone()],
        })
    }

    fn unlinked_artifacts(&self) -> Option<ContextGraphOptimization> {
        let unlinked_files: Vec<String> = self
            .ranked_paths
            .iter()
            .filter(|path| !self.linked_file_ids.contains(&format!("file:{path}")))
            .map(|path| (*path).clone())
            .collect();
        if unlinked_files.is_empty() {
            return None;
        }
        let count = unlinked_files.len();
        Some(ContextGraphOptimization {
            id: "opt-artifact-1".to_string(),
            kind: "artifact".to_string(),
            badge: "artefato".to_string(),
            message: format!(
                "{count} arquivo(s) ativo(s) ainda sem artefato vinculado no grafo. Registrar decisão ou spec reduz leitura repetida."
            ),
            files: unlinked_files.into_iter().take(MAX_UNLINKED_FILES_LISTED).collect(),
            card_ids: Vec::new(),
        })
    }

    fn merge_order(&self) -> Option<ContextGraphOptimization> {
        let conflict = self.conflict_files.first()?;
        let card_ids = &conflict.card_ids;
        if card_ids.len() < 2 {
            return None;
        }
        let path = &conflict.path;
        Some(ContextGraphOptimization {
            id: "opt-order-1".to_string(),
            kind: "order".to_string(),
            badge: "ordem".to_string(),
            message: format!(
                "{} depende de {path}, também tocado por {}. Concluir {} primeiro reduz conflitos de merge.",
                card_ids[1], card_ids[0], card_ids[0]
            ),
            files: vec![path.clone()],
            card_ids: card_ids.clone(),
        })
    }
}
