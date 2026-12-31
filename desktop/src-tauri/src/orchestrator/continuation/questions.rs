const FENCE: &str = "```";
const INLINE_CODE: char = '`';
const EMPHASIS: [&str; 2] = ["**", "__"];
const BULLETS: [&str; 3] = ["- ", "* ", "+ "];
const ORDINAL_ENDS: [&str; 2] = [". ", ") "];
const LABEL_MAX_CHARS: usize = 40;
// Pergunta curta ("Você aprova?") não se sustenta sozinha: leva junto a frase anterior.
const SHORT_QUESTION_CHARS: usize = 40;

// Perguntas que a resposta faz ao usuário, uma por linha, sem markdown e com o rótulo da linha ("Meta: ...").
// Só conta frase terminada em "?": interrogação dentro de URL, código ou bloco cercado não é pergunta.
pub fn reply_questions(text: &str) -> Vec<String> {
    prose_lines(text).iter().filter_map(|line| question_of(line)).map(|question| without_code_marks(&question)).collect()
}

// Frases interrogativas no texto todo, mesmo várias na mesma linha.
pub fn question_count(text: &str) -> usize {
    prose_lines(text)
        .iter()
        .map(|line| sentences(line).iter().filter(|sentence| is_question(sentence)).count())
        .sum()
}

// O "??" solto do git status não pergunta nada: a interrogação precisa fechar uma palavra.
fn is_question(sentence: &str) -> bool {
    let asked = sentence.trim_end_matches('?');
    asked.len() < sentence.len() && asked.ends_with(|last: char| !last.is_whitespace())
}

fn prose_lines(text: &str) -> Vec<String> {
    let mut in_fence = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        if line.trim_start().starts_with(FENCE) {
            in_fence = !in_fence;
        } else if !in_fence {
            lines.push(unmarked_line(line));
        }
    }
    lines
}

// Linha sem marcador de título, citação ou lista e sem ênfase nem código inline.
pub fn plain_line(line: &str) -> String {
    without_code_marks(&unmarked_line(line))
}

// As crases ficam para quem procura pergunta saber o que é código.
fn unmarked_line(line: &str) -> String {
    let text = line.trim().trim_start_matches(['#', '>']).trim_start();
    let mut unmarked = strip_list_marker(text).to_string();
    for mark in EMPHASIS {
        unmarked = unmarked.replace(mark, "");
    }
    unmarked.trim().to_string()
}

fn without_code_marks(text: &str) -> String {
    text.replace(INLINE_CODE, "").trim().to_string()
}

fn strip_list_marker(text: &str) -> &str {
    if let Some(rest) = BULLETS.iter().find_map(|bullet| text.strip_prefix(bullet)) {
        return rest.trim_start();
    }
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    if digits == 0 {
        return text;
    }
    ORDINAL_ENDS
        .iter()
        .find_map(|end| text[digits..].strip_prefix(end))
        .map_or(text, str::trim_start)
}

fn question_of(text: &str) -> Option<String> {
    let (label, body) = split_label(text);
    let parts = sentences(body);
    let first = parts.iter().position(|sentence| is_question(sentence))?;
    let last = parts.iter().rposition(|sentence| is_question(sentence))?;
    let start = if first > 0 && parts[first].chars().count() < SHORT_QUESTION_CHARS { first - 1 } else { first };
    let question = parts[start..=last].join(" ");
    Some(match label {
        Some(label) => format!("{label}: {question}"),
        None => question,
    })
}

fn split_label(text: &str) -> (Option<&str>, &str) {
    match text.split_once(": ") {
        Some((head, rest)) if head.chars().count() <= LABEL_MAX_CHARS && !head.contains('?') && !rest.trim().is_empty() => {
            (Some(head.trim()), rest.trim())
        }
        _ => (None, text),
    }
}

// Fim de frase é pontuação seguida de espaço ou do fim da linha; "package.json" e "?client_id=" não cortam, nem a
// pontuação dentro de código inline (`{ paused? }`) ou de trechos citados entre aspas (`"Ember · Travado?"`).
fn sentences(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut in_code = false;
    let mut quote: Option<char> = None;
    let mut prev: Option<char> = None;
    let mut chars = text.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        if quote.is_none() && ch == INLINE_CODE {
            in_code = !in_code;
        } else if !in_code {
            match quote {
                Some(open) if matches_closing_quote(open, ch) => quote = None,
                None if is_opening_quote(ch, prev) => quote = Some(ch),
                _ => {}
            }
        }
        let ends = !in_code
            && quote.is_none()
            && matches!(ch, '.' | '?' | '!')
            && chars.peek().is_none_or(|(_, next)| next.is_whitespace());
        if ends {
            let end = index + ch.len_utf8();
            parts.push(text[start..end].trim());
            start = end;
        }
        prev = Some(ch);
    }
    parts.push(text[start..].trim());
    parts.retain(|part| !part.is_empty());
    parts
}

fn is_opening_quote(ch: char, prev: Option<char>) -> bool {
    match ch {
        '"' | '\u{201c}' => true,
        // Apóstrofo no meio de palavra (it's, d'água) não abre citação.
        '\'' | '\u{2018}' => prev.is_none_or(|p| !p.is_alphanumeric()),
        _ => false,
    }
}

fn matches_closing_quote(open: char, ch: char) -> bool {
    match open {
        '"' => ch == '"',
        '\u{201c}' => ch == '\u{201d}' || ch == '"',
        '\'' => ch == '\'',
        '\u{2018}' => ch == '\u{2019}' || ch == '\'',
        _ => false,
    }
}
