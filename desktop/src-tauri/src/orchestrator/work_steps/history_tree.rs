use crate::i18n::{self, Locale};

use super::handoff::HandoffMessage;
use super::sections::{body_budget, clean, entry_prefix, with_header};
use super::text::{char_len, truncate_chars};

const OLDER_HEADER_KEY: &str = "orchestrator.handoff.olderHeader";
const LEAF_DIGEST_CHARS: usize = 160;
const MIN_HALF_DIGEST_CHARS: usize = 12;
const NODE_SEPARATOR: &str = " / ";
const MAX_LABEL_AUTHORS: usize = 3;
const AUTHOR_SEPARATOR: &str = ", ";
const ELLIPSIS: &str = "…";

// Nó da árvore de resumos: uma mensagem (folha) ou o resumo de várias mensagens vizinhas.
struct Node {
    count: usize,
    authors: Vec<String>,
    text: String,
}

impl Node {
    fn leaf(message: &HandoffMessage) -> Option<Self> {
        let text = clean(&message.text);
        if text.is_empty() {
            return None;
        }
        let author = clean(&message.author);
        Some(Self {
            count: 1,
            authors: if author.is_empty() { Vec::new() } else { vec![author] },
            text: truncate_chars(&text, LEAF_DIGEST_CHARS),
        })
    }

    // O pai nunca é maior que o maior filho: cada fusão devolve a densidade de um dos dois.
    fn merge(older: Self, newer: Self) -> Self {
        let size = char_len(&older.text).max(char_len(&newer.text));
        let half = (size.saturating_sub(char_len(NODE_SEPARATOR)) / 2).max(MIN_HALF_DIGEST_CHARS);
        let text = format!(
            "{}{NODE_SEPARATOR}{}",
            truncate_chars(&older.text, half),
            truncate_chars(&newer.text, half)
        );
        let mut authors = older.authors;
        for author in newer.authors {
            if !authors.contains(&author) {
                authors.push(author);
            }
        }
        Self { count: older.count + newer.count, authors, text }
    }

    fn render(&self, locale: Locale) -> String {
        if self.count == 1 {
            let prefix = self.authors.first().map_or_else(|| entry_prefix(""), |author| entry_prefix(author));
            return format!("{prefix}{}", self.text);
        }
        let count = self.count.to_string();
        if self.authors.is_empty() {
            return i18n::format(locale, "orchestrator.handoff.treeNodeNoAuthor", &[("count", &count), ("text", &self.text)]);
        }
        let mut authors = self.authors.iter().take(MAX_LABEL_AUTHORS).cloned().collect::<Vec<_>>().join(AUTHOR_SEPARATOR);
        if self.authors.len() > MAX_LABEL_AUTHORS {
            authors.push_str(ELLIPSIS);
        }
        i18n::format(locale, "orchestrator.handoff.treeNode", &[("count", &count), ("authors", &authors), ("text", &self.text)])
    }
}

fn cost(nodes: &[Node], locale: Locale) -> usize {
    nodes.iter().map(|node| char_len(&node.render(locale)) + 1).sum()
}

// Uma passada funde pares vizinhos do mais antigo para o mais novo e para assim que o orçamento fecha:
// o que está mais longe do presente é o que perde detalhe primeiro.
fn merge_pass(nodes: Vec<Node>, locale: Locale, budget: usize) -> Vec<Node> {
    let mut total = cost(&nodes, locale);
    let mut merged = Vec::with_capacity(nodes.len());
    let mut pending = nodes.into_iter();
    while let Some(first) = pending.next() {
        if total <= budget {
            merged.push(first);
            continue;
        }
        let Some(second) = pending.next() else {
            merged.push(first);
            break;
        };
        let before = char_len(&first.render(locale)) + char_len(&second.render(locale)) + 2;
        let node = Node::merge(first, second);
        total = total - before + char_len(&node.render(locale)) + 1;
        merged.push(node);
    }
    merged.extend(pending);
    merged
}

fn fit(mut nodes: Vec<Node>, locale: Locale, budget: usize) -> Vec<Node> {
    while nodes.len() > 1 && cost(&nodes, locale) > budget {
        nodes = merge_pass(nodes, locale, budget);
    }
    if let Some(node) = nodes.last_mut().filter(|node| char_len(&node.render(locale)) + 1 > budget) {
        let overflow = char_len(&node.render(locale)) + 1 - budget;
        node.text = truncate_chars(&node.text, char_len(&node.text).saturating_sub(overflow));
    }
    nodes
}

// Camada de histórico antigo: todas as mensagens entram, as mais distantes em resumos de resumos.
pub(super) fn history_tree_section(locale: Locale, messages: &[HandoffMessage], budget: usize) -> String {
    let Some(body_budget) = body_budget(locale, OLDER_HEADER_KEY, budget).filter(|_| !messages.is_empty()) else {
        return String::new();
    };
    let leaves: Vec<Node> = messages.iter().filter_map(Node::leaf).collect();
    if leaves.is_empty() {
        return String::new();
    }
    let entries: Vec<String> = fit(leaves, locale, body_budget).iter().map(|node| node.render(locale)).collect();
    if entries.iter().all(|entry| entry.trim().is_empty()) {
        return String::new();
    }
    with_header(locale, OLDER_HEADER_KEY, entries.into_iter().rev().collect())
}
