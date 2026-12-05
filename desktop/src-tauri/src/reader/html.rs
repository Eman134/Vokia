use dom_smoothie::{Config, Readability};
use htmd::HtmlToMarkdown;

// Abaixo disso o Readability provavelmente pegou só um fragmento; vale a página inteira sem o "chrome".
const THIN_CONTENT_CHARS: usize = 200;
const ALWAYS_SKIPPED: [&str; 7] = ["head", "script", "style", "noscript", "template", "svg", "iframe"];
// Mesmos cortes do `onlyMainContent` da Firecrawl: navegação, rodapé e formulários não são conteúdo.
const CHROME_TAGS: [&str; 6] = ["nav", "header", "footer", "aside", "form", "button"];

pub(super) struct HtmlPage {
    pub title: Option<String>,
    pub markdown: String,
}

pub(super) fn to_markdown(html: &str, url: Option<&str>, only_main_content: bool) -> HtmlPage {
    let main = only_main_content.then(|| main_content(html, url)).flatten();
    match main {
        Some(page) => page,
        None => HtmlPage {
            title: page_title(html),
            markdown: convert(html, only_main_content),
        },
    }
}

pub(super) fn visible_chars(markdown: &str) -> usize {
    markdown.chars().filter(|char| char.is_alphanumeric()).count()
}

fn main_content(html: &str, url: Option<&str>) -> Option<HtmlPage> {
    let mut readability = Readability::new(html, url, Some(Config::default())).ok()?;
    let article = readability.parse().ok()?;
    let markdown = convert(&article.content, true);
    (visible_chars(&markdown) >= THIN_CONTENT_CHARS).then(|| HtmlPage {
        title: Some(article.title.to_string()).filter(|title| !title.trim().is_empty()),
        markdown,
    })
}

fn convert(html: &str, skip_chrome: bool) -> String {
    let mut skipped: Vec<&str> = ALWAYS_SKIPPED.to_vec();
    if skip_chrome {
        skipped.extend(CHROME_TAGS);
    }
    HtmlToMarkdown::builder()
        .skip_tags(skipped)
        .build()
        .convert(html)
        .unwrap_or_default()
}

fn page_title(html: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let open = lower.find("<title")?;
    let start = open + lower[open..].find('>')? + 1;
    let end = start + lower[start..].find("</title>")?;
    let title = html.get(start..end)?.trim();
    (!title.is_empty()).then(|| title.to_string())
}
