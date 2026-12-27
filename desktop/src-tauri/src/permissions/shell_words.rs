// Divide um comando de shell em trechos executados e palavras, respeitando aspas, substituições e heredocs.
#[derive(Default)]
pub(super) struct Segment {
    pub words: Vec<String>,
    // Alvos de `>` e `>>`: o trecho grava neles, seja qual for o programa.
    pub outputs: Vec<String>,
}

#[derive(Default)]
pub(super) struct ParsedCommand {
    pub segments: Vec<Segment>,
    // Conteúdo de `$(...)` e de crases: também executa.
    pub nested: Vec<String>,
}

const HEREDOC_MARK: &str = "<<";

// `None` quando aspas ou heredoc não fecham: sem entender o comando, quem chama pergunta ao usuário.
pub(super) fn parse(command: &str) -> Option<ParsedCommand> {
    let joined = command.replace("\r\n", "\n").replace("\\\n", " ");
    let mut parser = Parser { parsed: ParsedCommand::default(), segment: Segment::default(), word: None, redirecting: false };
    let text = parser.without_heredocs(&joined)?;
    parser.scan(&text.chars().collect::<Vec<_>>())?;
    parser.end_segment();
    Some(parser.parsed)
}

struct Parser {
    parsed: ParsedCommand,
    segment: Segment,
    word: Option<String>,
    redirecting: bool,
}

impl Parser {
    // O corpo do heredoc é dado, não comando. Sem aspas no marcador, as substituições dentro dele ainda executam.
    fn without_heredocs(&mut self, command: &str) -> Option<String> {
        let mut kept = Vec::new();
        let mut lines = command.lines();
        while let Some(line) = lines.next() {
            let Some(Heredoc { delimiter, quoted, command }) = heredoc_of(line) else {
                kept.push(line.to_string());
                continue;
            };
            kept.push(command);
            loop {
                let text = lines.next()?;
                if text.trim() == delimiter {
                    break;
                }
                if !quoted {
                    self.parsed.nested.extend(substitutions(text));
                }
            }
        }
        Some(kept.join("\n"))
    }

    fn scan(&mut self, chars: &[char]) -> Option<()> {
        let mut at = 0;
        while at < chars.len() {
            match chars[at] {
                '\'' => at = self.single_quoted(chars, at + 1)?,
                '"' => at = self.double_quoted(chars, at + 1)?,
                '`' => at = self.substitution(chars, at + 1, '`')?,
                '$' if chars.get(at + 1) == Some(&'(') => at = self.substitution(chars, at + 2, ')')?,
                '#' if self.word.is_none() => {
                    at = chars[at..].iter().position(|c| *c == '\n').map_or(chars.len(), |end| at + end);
                    continue;
                }
                '&' if at > 0 && chars[at - 1] == '>' || chars.get(at + 1) == Some(&'>') && chars[at] == '&' => self.end_word(),
                ';' | '|' | '&' | '\n' | '(' | ')' => self.end_segment(),
                '>' => {
                    self.end_word();
                    self.redirecting = true;
                }
                '<' => self.end_word(),
                c if c.is_whitespace() => self.end_word(),
                c => self.push(c),
            }
            at += 1;
        }
        Some(())
    }

    fn single_quoted(&mut self, chars: &[char], start: usize) -> Option<usize> {
        let end = start + chars[start..].iter().position(|c| *c == '\'')?;
        self.word.get_or_insert_default().extend(&chars[start..end]);
        Some(end)
    }

    fn double_quoted(&mut self, chars: &[char], start: usize) -> Option<usize> {
        self.word.get_or_insert_default();
        let mut at = start;
        loop {
            match *chars.get(at)? {
                '"' => return Some(at),
                '\\' if chars.get(at + 1) == Some(&'"') => {
                    self.push('"');
                    at += 1;
                }
                '`' => at = self.substitution(chars, at + 1, '`')?,
                '$' if chars.get(at + 1) == Some(&'(') => at = self.substitution(chars, at + 2, ')')?,
                c => self.push(c),
            }
            at += 1;
        }
    }

    // Guarda o conteúdo para ser avaliado e deixa `$()` na palavra: quem apaga por variável precisa perguntar.
    fn substitution(&mut self, chars: &[char], start: usize, close: char) -> Option<usize> {
        let end = closing(chars, start, close)?;
        self.parsed.nested.push(chars[start..end].iter().collect());
        self.word.get_or_insert_default().push_str("$()");
        Some(end)
    }

    fn push(&mut self, c: char) {
        self.word.get_or_insert_default().push(c);
    }

    fn end_word(&mut self) {
        let Some(word) = self.word.take() else {
            return;
        };
        if std::mem::take(&mut self.redirecting) {
            self.segment.outputs.push(word);
        } else {
            self.segment.words.push(word);
        }
    }

    fn end_segment(&mut self) {
        self.end_word();
        self.redirecting = false;
        let segment = std::mem::take(&mut self.segment);
        if !segment.words.is_empty() || !segment.outputs.is_empty() {
            self.parsed.segments.push(segment);
        }
    }
}

fn closing(chars: &[char], start: usize, close: char) -> Option<usize> {
    let mut depth = 0usize;
    for (offset, c) in chars[start..].iter().enumerate() {
        match *c {
            c if c == close && depth == 0 => return Some(start + offset),
            '(' if close == ')' => depth += 1,
            ')' if close == ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

struct Heredoc<'a> {
    delimiter: &'a str,
    quoted: bool,
    // A linha sem o marcador: senão ele viraria argumento, e `bash <<EOF` pareceria rodar um arquivo `EOF`.
    command: String,
}

fn heredoc_of(line: &str) -> Option<Heredoc<'_>> {
    let (before, after) = line.split_once(HEREDOC_MARK)?;
    if ['\'', '"'].iter().any(|quote| before.matches(*quote).count() % 2 == 1) {
        return None;
    }
    let raw = after.trim_start_matches('-').trim_start();
    if raw.starts_with('<') {
        return None;
    }
    let quoted = raw.starts_with(['\'', '"']);
    let name = raw.trim_start_matches(['\'', '"']);
    let end = name.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(name.len());
    name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_').then(|| Heredoc {
        delimiter: &name[..end],
        quoted,
        command: format!("{before} {}", name[end..].trim_start_matches(['\'', '"'])),
    })
}

fn substitutions(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut found = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let open = match chars[at] {
            '`' => Some((at + 1, '`')),
            '$' if chars.get(at + 1) == Some(&'(') => Some((at + 2, ')')),
            _ => None,
        };
        if let Some((start, close)) = open {
            // Sem fechamento na mesma linha, o resto dela é avaliado como comando.
            let end = closing(&chars, start, close).unwrap_or(chars.len());
            found.push(chars[start..end].iter().collect());
            at = end;
        }
        at += 1;
    }
    found
}
