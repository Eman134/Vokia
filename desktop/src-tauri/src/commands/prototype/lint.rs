use crate::i18n::{format, Locale};

pub(super) const MAX_FRAMES: usize = 24;
pub(super) const MAX_FRAME_HTML_BYTES: usize = 256 * 1024;
const NEAR_LIMIT_BYTES: usize = MAX_FRAME_HTML_BYTES * 4 / 5;
pub(super) const MAX_REPORTED_TAGS: usize = 6;

const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source", "track", "wbr",
];
// O navegador fecha estas sozinho; não acusar como "aberta".
const AUTO_CLOSED_TAGS: &[&str] = &[
    "html", "head", "body", "p", "li", "dt", "dd", "tr", "td", "th", "thead", "tbody", "tfoot", "option", "colgroup",
];
const RAW_TEXT_TAGS: &[&str] = &["script", "style", "textarea", "title"];

pub(super) struct Tag {
    pub(super) name: String,
    pub(super) closing: bool,
    self_closing: bool,
    pub(super) attrs: String,
}

// Varre tags sem montar árvore: basta para apontar o que ficou aberto num HTML escrito em partes.
pub(super) fn scan_tags(html: &str) -> Vec<Tag> {
    let lower = html.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    let mut tags = Vec::new();
    let mut i = 0;
    while let Some(rel) = lower[i..].find('<') {
        let start = i + rel;
        if lower[start..].starts_with("<!--") {
            i = lower[start..].find("-->").map_or(lower.len(), |end| start + end + 3);
            continue;
        }
        let Some(end_rel) = lower[start..].find('>') else { break };
        let end = start + end_rel;
        let inner = &html[start + 1..end];
        i = end + 1;
        if inner.starts_with('!') || inner.starts_with('?') {
            continue;
        }
        let closing = inner.starts_with('/');
        let body = inner.trim_start_matches('/');
        let name: String = body.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-').collect::<String>().to_ascii_lowercase();
        if name.is_empty() {
            continue;
        }
        let self_closing = inner.trim_end().ends_with('/');
        tags.push(Tag { attrs: body[name.len()..].to_string(), name: name.clone(), closing, self_closing });
        if !closing && RAW_TEXT_TAGS.contains(&name.as_str()) {
            let close = format!("</{name}");
            i = lower[i..].find(&close).map_or(bytes.len(), |rel_close| i + rel_close);
        }
    }
    tags
}

fn needs_close(name: &str) -> bool {
    !AUTO_CLOSED_TAGS.contains(&name)
}

// Um ancestral fechado (ex.: </body>) encerra os filhos ainda abertos: esses também contam como "não fechados".
fn unclosed_tags(tags: &[Tag]) -> (Vec<String>, Vec<String>) {
    let mut stack: Vec<String> = Vec::new();
    let mut open = Vec::new();
    let mut stray = Vec::new();
    for tag in tags {
        if VOID_TAGS.contains(&tag.name.as_str()) || tag.self_closing {
            continue;
        }
        if !tag.closing {
            stack.push(tag.name.clone());
            continue;
        }
        match stack.iter().rposition(|name| *name == tag.name) {
            Some(pos) => open.extend(stack.drain(pos..).skip(1).filter(|name| needs_close(name))),
            None => stray.push(tag.name.clone()),
        }
    }
    open.extend(stack.into_iter().filter(|name| needs_close(name)));
    (open, stray)
}

pub(super) fn attr_value<'a>(attrs: &'a str, name: &str) -> Option<&'a str> {
    let lower = attrs.to_ascii_lowercase();
    let pos = lower.find(&format!("{name}="))?;
    let rest = &attrs[pos + name.len() + 1..];
    let quote = rest.chars().next()?;
    if quote == '"' || quote == '\'' {
        rest[1..].split(quote).next()
    } else {
        rest.split(|c: char| c.is_whitespace()).next()
    }
}

fn joined(names: &[String]) -> String {
    names.iter().take(MAX_REPORTED_TAGS).map(|name| format!("<{name}>")).collect::<Vec<_>>().join(", ")
}

// Avisos, não erros: o frame é gravado mesmo incompleto e o agente corrige na próxima revisão.
pub(super) fn lint_frame_html(locale: Locale, html: &str, frame_ids: &[String]) -> Vec<String> {
    let tags = scan_tags(html);
    let mut warnings = Vec::new();
    let (open, stray) = unclosed_tags(&tags);
    if !open.is_empty() {
        warnings.push(format(locale, "prototype.lint.unclosed", &[("tags", &joined(&open))]));
    }
    if !stray.is_empty() {
        warnings.push(format(locale, "prototype.lint.strayClose", &[("tags", &joined(&stray))]));
    }
    let missing_alt = tags.iter().filter(|tag| !tag.closing && tag.name == "img" && attr_value(&tag.attrs, "alt").is_none()).count();
    if missing_alt > 0 {
        warnings.push(format(locale, "prototype.lint.imgAlt", &[("count", &missing_alt.to_string())]));
    }
    for tag in tags.iter().filter(|tag| !tag.closing && (tag.name == "script" || tag.name == "link")) {
        let url = attr_value(&tag.attrs, "src").or_else(|| attr_value(&tag.attrs, "href")).unwrap_or("");
        if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("//") {
            warnings.push(format(locale, "prototype.lint.externalResource", &[("url", url)]));
        }
    }
    for tag in tags.iter().filter(|tag| !tag.closing) {
        if let Some(target) = attr_value(&tag.attrs, "data-go-to") {
            if !frame_ids.iter().any(|id| id == target) {
                warnings.push(format(locale, "prototype.lint.missingGoTo", &[("target", target)]));
            }
        }
    }
    let dead_anchors = tags
        .iter()
        .filter(|tag| !tag.closing && tag.name == "a" && attr_value(&tag.attrs, "data-go-to").is_none())
        .filter(|tag| attr_value(&tag.attrs, "href").is_none_or(|href| matches!(href.trim(), "" | "#")))
        .count();
    if dead_anchors > 0 {
        warnings.push(format(locale, "prototype.lint.deadAnchor", &[("count", &dead_anchors.to_string())]));
    }
    if html.len() > NEAR_LIMIT_BYTES {
        warnings.push(format(locale, "prototype.lint.nearLimit", &[("bytes", &html.len().to_string()), ("limit", &MAX_FRAME_HTML_BYTES.to_string())]));
    }
    warnings
}

pub(super) fn ensure_frame_size(locale: Locale, frame_id: &str, html: &str) -> Result<(), String> {
    if html.len() > MAX_FRAME_HTML_BYTES {
        return Err(format(
            locale,
            "prototype.errors.frameTooLarge",
            &[("frameId", frame_id), ("bytes", &html.len().to_string()), ("limit", &MAX_FRAME_HTML_BYTES.to_string())],
        ));
    }
    Ok(())
}
