use std::collections::BTreeMap;

const OPEN_TAG: &str = "<v-component";
const CLOSE_TAG: &str = "</v-component>";
const SLOT: &str = "slot";
const MAX_DEPTH: usize = 4;

struct ComponentTag<'a> {
    attributes: BTreeMap<&'a str, &'a str>,
    slot: &'a str,
    end: usize,
}

impl<'a> ComponentTag<'a> {
    // `lower` é o mesmo HTML em minúsculas ASCII, com os mesmos índices de byte.
    fn parse(html: &'a str, lower: &str, start: usize) -> Option<Self> {
        let attributes_start = start + OPEN_TAG.len();
        let open_end = attributes_start + html[attributes_start..].find('>')?;
        let text = &html[attributes_start..open_end];
        if !text.is_empty() && !text.starts_with(|c: char| c.is_whitespace() || c == '/') {
            return None;
        }
        let content = open_end + 1;
        if text.ends_with('/') {
            return Some(Self { attributes: attributes_of(text), slot: "", end: content });
        }
        let close = content + lower[content..].find(CLOSE_TAG)?;
        Some(Self { attributes: attributes_of(text), slot: &html[content..close], end: close + CLOSE_TAG.len() })
    }
}

fn is_name_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-' || c == '_'
}

fn attributes_of(mut text: &str) -> BTreeMap<&str, &str> {
    let mut attributes = BTreeMap::new();
    while let Some((before, after)) = text.split_once('=') {
        text = after;
        let before = before.trim_end();
        let key = &before[before.trim_end_matches(is_name_char).len()..];
        if let Some((value, rest)) = after.trim_start().strip_prefix('"').and_then(|quoted| quoted.split_once('"')) {
            attributes.insert(key, value);
            text = rest;
        }
    }
    attributes
}

// Troca cada {{chave}}; `None` mantém o marcador como está.
fn fill<'a>(template: &str, value_of: impl Fn(&str) -> Option<&'a str>) -> String {
    let mut output = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        output.push_str(&rest[..start]);
        let marker = &rest[start..];
        let found = marker.find("}}").and_then(|end| {
            let key = marker[2..end].trim();
            let valid = !key.is_empty() && key.chars().all(is_name_char);
            valid.then(|| value_of(key)).flatten().map(|value| (value, end + 2))
        });
        let (text, consumed) = found.unwrap_or((&marker[..2], 2));
        output.push_str(text);
        rest = &marker[consumed..];
    }
    output + rest
}

// Espelha expandPrototypeComponents do frontend: fora do Vokia não há quem expanda <v-component> no navegador.
pub(super) fn expand_components(html: &str, components: &BTreeMap<String, String>) -> String {
    expand(html, components, 0)
}

fn expand(html: &str, components: &BTreeMap<String, String>, depth: usize) -> String {
    if depth > MAX_DEPTH || components.is_empty() {
        return html.to_string();
    }
    let lower = html.to_ascii_lowercase();
    let mut output = String::with_capacity(html.len());
    let mut cursor = 0;
    while let Some(start) = lower[cursor..].find(OPEN_TAG).map(|found| cursor + found) {
        output.push_str(&html[cursor..start]);
        let Some(tag) = ComponentTag::parse(html, &lower, start) else {
            output.push_str(&html[start..start + OPEN_TAG.len()]);
            cursor = start + OPEN_TAG.len();
            continue;
        };
        match tag.attributes.get("name").and_then(|name| components.get(*name)) {
            Some(template) => {
                let slotted = fill(template, |key| (key == SLOT).then_some(tag.slot));
                let rendered = fill(&slotted, |key| Some(tag.attributes.get(key).copied().unwrap_or_default()));
                output.push_str(&expand(&rendered, components, depth + 1));
            }
            None => output.push_str(&html[start..tag.end]),
        }
        cursor = tag.end;
    }
    output + &html[cursor..]
}
