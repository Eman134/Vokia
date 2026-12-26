use std::collections::HashMap;
use std::path::Path;

const MIN_IDENTIFIER_LEN: usize = 2;
const RUST_MODIFIERS: [&str; 5] = ["pub", "async", "unsafe", "extern", "default"];
const RUST_CONST_FN_PREFIXES: [&str; 4] = ["fn", "async", "unsafe", "extern"];
const SCRIPT_MODIFIERS: [&str; 4] = ["export", "default", "declare", "abstract"];
const SCRIPT_BINDINGS: [&str; 3] = ["const", "let", "var"];

#[derive(Clone, Copy)]
pub(super) enum Language {
    Rust,
    Script,
    Python,
    Go,
}

#[derive(Clone, Debug)]
pub(super) struct SymbolDef {
    pub name: String,
    pub kind: &'static str,
    pub line: u32,
}

#[derive(Default)]
pub(super) struct FileSymbols {
    pub symbols: Vec<SymbolDef>,
    pub refs: HashMap<String, Vec<u32>>,
}

impl Language {
    pub(super) fn from_path(path: &Path) -> Option<Self> {
        match path.extension()?.to_str()? {
            "rs" => Some(Self::Rust),
            "ts" | "tsx" | "js" | "jsx" | "mjs" | "cjs" | "vue" => Some(Self::Script),
            "py" => Some(Self::Python),
            "go" => Some(Self::Go),
            _ => None,
        }
    }

    fn definition(self, line: &str) -> Option<(&'static str, String)> {
        match self {
            Self::Rust => rust_definition(line),
            Self::Script => script_definition(line),
            Self::Python => python_definition(line),
            Self::Go => go_definition(line),
        }
    }
}

// Extração por linha, sem resolução semântica: definições por palavra-chave e todas as ocorrências de identificadores.
pub(super) fn index_text(language: Language, text: &str) -> FileSymbols {
    let mut out = FileSymbols::default();
    for (idx, line) in text.lines().enumerate() {
        let number = idx as u32 + 1;
        if let Some((kind, name)) = language.definition(line) {
            out.symbols.push(SymbolDef { name, kind, line: number });
        }
        for word in identifiers(line) {
            let lines = out.refs.entry(word.to_string()).or_default();
            if lines.last() != Some(&number) {
                lines.push(number);
            }
        }
    }
    out
}

fn is_ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

fn identifiers(line: &str) -> impl Iterator<Item = &str> {
    line.split(|c: char| !is_ident_char(c))
        .filter(|word| word.chars().count() >= MIN_IDENTIFIER_LEN && !word.starts_with(|c: char| c.is_ascii_digit()))
}

fn leading_word(text: &str) -> &str {
    let end = text.find(|c: char| !is_ident_char(c)).unwrap_or(text.len());
    &text[..end]
}

fn after_word(text: &str) -> &str {
    text[leading_word(text).len()..].trim_start()
}

fn named(kind: &'static str, rest: &str) -> Option<(&'static str, String)> {
    let name = leading_word(rest);
    (!name.is_empty() && name != "_").then(|| (kind, name.to_string()))
}

fn skip_balanced<'a>(text: &'a str, open: char, close: char) -> Option<&'a str> {
    let mut depth = 0usize;
    for (idx, c) in text.char_indices() {
        if c == open {
            depth += 1;
        } else if c == close {
            depth -= 1;
            if depth == 0 {
                return Some(text[idx + c.len_utf8()..].trim_start());
            }
        }
    }
    None
}

fn rust_definition(line: &str) -> Option<(&'static str, String)> {
    let mut rest = line.trim_start();
    loop {
        let word = leading_word(rest);
        let after = after_word(rest);
        let is_const_fn = word == "const" && RUST_CONST_FN_PREFIXES.contains(&leading_word(after));
        if !RUST_MODIFIERS.contains(&word) && !is_const_fn {
            break;
        }
        rest = after;
        if rest.starts_with('(') {
            rest = skip_balanced(rest, '(', ')')?;
        } else if let Some(quoted) = rest.strip_prefix('"') {
            rest = quoted.split_once('"')?.1.trim_start();
        }
    }
    let keyword = leading_word(rest);
    let after = after_word(rest);
    match keyword {
        "fn" => named("fn", after),
        "struct" => named("struct", after),
        "enum" => named("enum", after),
        "trait" => named("trait", after),
        "type" => named("type", after),
        "mod" => named("mod", after),
        "const" => named("const", after),
        "static" => named("static", after.strip_prefix("mut ").unwrap_or(after).trim_start()),
        "macro_rules" => named("macro", after.strip_prefix('!')?.trim_start()),
        "impl" => rust_impl_target(after),
        _ => None,
    }
}

fn rust_impl_target(header: &str) -> Option<(&'static str, String)> {
    let header = if header.starts_with('<') { skip_balanced(header, '<', '>')? } else { header };
    let header = header.split('{').next().unwrap_or(header);
    let target = header.split_once(" for ").map_or(header, |(_, ty)| ty).trim_start();
    let target = target.trim_start_matches(['&', '*']).trim_start();
    let path = target.split(['<', ' ']).next().unwrap_or(target);
    named("impl", path.rsplit("::").next().unwrap_or(path))
}

fn script_definition(line: &str) -> Option<(&'static str, String)> {
    let top_level = !line.starts_with(char::is_whitespace);
    let mut rest = line.trim_start();
    loop {
        let word = leading_word(rest);
        if !SCRIPT_MODIFIERS.contains(&word) && word != "async" {
            break;
        }
        rest = after_word(rest);
    }
    let keyword = leading_word(rest);
    let after = after_word(rest);
    match keyword {
        "function" => named("fn", after.trim_start_matches('*').trim_start()),
        "class" => named("class", after),
        "interface" => named("interface", after),
        "type" => named("type", after),
        "enum" => named("enum", after),
        _ if SCRIPT_BINDINGS.contains(&keyword) && top_level => match leading_word(after) {
            "enum" => named("enum", after_word(after)),
            _ => named("const", after),
        },
        _ => None,
    }
}

fn python_definition(line: &str) -> Option<(&'static str, String)> {
    let mut rest = line.trim_start();
    if leading_word(rest) == "async" {
        rest = after_word(rest);
    }
    match leading_word(rest) {
        "def" => named("fn", after_word(rest)),
        "class" => named("class", after_word(rest)),
        _ => None,
    }
}

fn go_definition(line: &str) -> Option<(&'static str, String)> {
    match leading_word(line) {
        "func" => {
            let after = after_word(line);
            let after = if after.starts_with('(') { skip_balanced(after, '(', ')')? } else { after };
            named("fn", after)
        }
        "type" => named("type", after_word(line)),
        _ => None,
    }
}
