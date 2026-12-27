const HEADING_MARKER: char = '#';
const FENCES: [&str; 2] = ["```", "~~~"];

// Texto de um arquivo de instruções dentro do teto, com os títulos das seções que ficaram de fora.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct InstructionExcerpt {
    pub(crate) text: String,
    pub(crate) total_chars: usize,
    pub(crate) omitted: Vec<String>,
    pub(crate) truncated: bool,
}

struct Section<'t> {
    title: Option<&'t str>,
    text: &'t str,
}

impl InstructionExcerpt {
    // Mantém seções inteiras, na ordem do arquivo, enquanto couberem: regra cortada no meio engana mais que a ausente.
    pub(crate) fn of(text: &str, max_chars: usize) -> Self {
        let text = text.trim();
        let total_chars = text.chars().count();
        if total_chars <= max_chars {
            return Self { text: text.to_string(), total_chars, omitted: Vec::new(), truncated: false };
        }
        let mut kept = String::new();
        let mut used = 0;
        let mut omitted = Vec::new();
        for section in sections(text) {
            let size = section.text.chars().count();
            if used + size <= max_chars {
                kept.push_str(section.text);
                used += size;
            } else if used == 0 {
                // Nada coube ainda: sem isto um arquivo de seção única sairia vazio.
                kept.push_str(clip(section.text, max_chars));
                used = max_chars;
                omitted.extend(section.title.map(str::to_string));
            } else {
                omitted.extend(section.title.map(str::to_string));
            }
        }
        Self { text: kept.trim_end().to_string(), total_chars, omitted, truncated: true }
    }
}

pub(super) fn clip(text: &str, max_chars: usize) -> &str {
    text.char_indices().nth(max_chars).map_or(text, |(cut, _)| &text[..cut])
}

fn sections(text: &str) -> Vec<Section<'_>> {
    let mut starts = vec![(0, None)];
    let mut fenced = false;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if FENCES.iter().any(|fence| trimmed.starts_with(fence)) {
            fenced = !fenced;
        } else if let Some(title) = heading(trimmed).filter(|_| !fenced) {
            if offset == 0 {
                starts[0].1 = Some(title);
            } else {
                starts.push((offset, Some(title)));
            }
        }
        offset += line.len();
    }
    let ends = starts.iter().skip(1).map(|(start, _)| *start).chain([text.len()]);
    starts.iter().zip(ends).map(|((start, title), end)| Section { title: *title, text: &text[*start..end] }).collect()
}

fn heading(line: &str) -> Option<&str> {
    let title = line.trim_start_matches(HEADING_MARKER);
    (title.len() < line.len() && title.starts_with(' ')).then(|| title.trim())
}

#[cfg(test)]
#[path = "../../tests/instruction_excerpt_tests.rs"]
mod tests;
