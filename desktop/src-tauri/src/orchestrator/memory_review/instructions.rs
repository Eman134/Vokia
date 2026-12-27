use std::collections::HashSet;
use std::path::Path;

use crate::orchestrator::project_instructions::root_instructions;

use super::dedup::memory_significant_tokens;

// Abaixo do limiar de duplicata entre memórias: o revisor reescreve a regra com outras palavras, e uma paráfrase de
// item do CLAUDE.md fica em torno de metade dos termos em comum.
const COVERED_SHARE: f64 = 0.5;
const MIN_COMPARABLE_TOKENS: usize = 3;
const LIST_MARKERS: [&str; 3] = ["- ", "* ", "+ "];
const HEADING_MARKER: char = '#';

// O CLAUDE.md/AGENTS.md da raiz vai em toda sessão: fato que só o repete não é memória.
pub(super) struct InstructionFiles {
    passages: Vec<HashSet<String>>,
}

impl InstructionFiles {
    pub(super) fn load(project_dir: Option<&Path>) -> Self {
        let passages = project_dir
            .map(root_instructions)
            .unwrap_or_default()
            .iter()
            .flat_map(|(_, excerpt)| passages(&excerpt.text))
            .map(|passage| memory_significant_tokens(&passage))
            .filter(|tokens| tokens.len() >= MIN_COMPARABLE_TOKENS)
            .collect();
        Self { passages }
    }

    pub(super) fn cover(&self, fact: &str) -> bool {
        let tokens = memory_significant_tokens(fact);
        if tokens.len() < MIN_COMPARABLE_TOKENS {
            return false;
        }
        self.passages.iter().any(|passage| {
            let shared = passage.intersection(&tokens).count();
            shared as f64 / tokens.len().min(passage.len()) as f64 >= COVERED_SHARE
        })
    }
}

// Um parágrafo ou um item de lista por trecho: comparar com o arquivo inteiro diluiria a regra entre as outras.
fn passages(text: &str) -> Vec<String> {
    let mut passages = vec![String::new()];
    for line in text.lines() {
        let trimmed = line.trim_start();
        let starts_new = trimmed.is_empty()
            || trimmed.starts_with(HEADING_MARKER)
            || LIST_MARKERS.iter().any(|marker| trimmed.starts_with(marker))
            || is_ordered_item(trimmed);
        if starts_new {
            passages.push(String::new());
        }
        let current = passages.last_mut().expect("sempre há um trecho aberto");
        current.push_str(trimmed);
        current.push('\n');
    }
    passages.retain(|passage| !passage.trim().is_empty());
    passages
}

fn is_ordered_item(line: &str) -> bool {
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    digits > 0 && line[digits..].starts_with(". ")
}
