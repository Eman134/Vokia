use std::collections::HashSet;

use super::model::{SearchKind, ALL_SEARCH_KINDS};

pub const DEFAULT_SEARCH_LIMIT: usize = 20;
pub const MAX_SEARCH_LIMIT: usize = 100;
const MAX_QUERY_TOKENS: usize = 16;

/// Sanitiza texto livre do usuário para uma consulta FTS5 segura com busca por prefixo.
/// Evita erros de sintaxe em operadores (`AND`, `OR`, `NOT`, `NEAR`), aspas, hífen, `+`, `*`, `:`, etc.
pub fn build_fts_query(raw: &str) -> Option<String> {
    let terms = fts_prefix_terms(raw, 1);
    (!terms.is_empty()).then(|| terms.join(" "))
}

/// Termos já escapados como frase com prefixo (`"termo"*`), cada um utilizável sozinho em `MATCH`.
pub(crate) fn fts_prefix_terms(raw: &str, min_term_chars: usize) -> Vec<String> {
    let mut terms: Vec<String> = Vec::new();
    let mut current = String::new();
    let push_term = |term: String, terms: &mut Vec<String>| {
        if term.chars().count() >= min_term_chars {
            terms.push(term);
        }
    };
    for ch in raw.chars() {
        if ch.is_alphanumeric() {
            current.push(ch);
        } else if !current.is_empty() {
            push_term(std::mem::take(&mut current), &mut terms);
            if terms.len() >= MAX_QUERY_TOKENS {
                break;
            }
        }
    }
    if !current.is_empty() && terms.len() < MAX_QUERY_TOKENS {
        push_term(current, &mut terms);
    }
    terms
        .into_iter()
        .map(|term| {
            let escaped = term.replace('"', "\"\"");
            format!("\"{escaped}\"*")
        })
        .collect()
}

pub fn resolve_kinds(kinds: Option<&[SearchKind]>) -> Vec<SearchKind> {
    match kinds {
        Some(list) if !list.is_empty() => {
            let mut seen = HashSet::with_capacity(list.len());
            let mut out = Vec::with_capacity(list.len());
            for &kind in list {
                if seen.insert(kind) {
                    out.push(kind);
                }
            }
            out
        }
        _ => ALL_SEARCH_KINDS.to_vec(),
    }
}

pub fn resolve_limit(limit: Option<usize>) -> usize {
    limit
        .unwrap_or(DEFAULT_SEARCH_LIMIT)
        .clamp(1, MAX_SEARCH_LIMIT)
}
