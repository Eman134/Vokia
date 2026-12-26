//! Condensa a saída de comandos antes de ela voltar ao agente: menos tokens, mesma informação útil.
//! Só remove ruído que não muda o significado (barras de progresso com `\r`, linhas idênticas
//! repetidas, blocos de linhas em branco e linhas gigantes); erros e resumos finais passam intactos.

const MAX_LINE_CHARS: usize = 2_000;
const LINE_KEEP_HEAD: usize = 1_200;
const LINE_KEEP_TAIL: usize = 400;

// Barra de progresso reescreve a mesma linha com `\r`: só o último estado interessa.
fn last_carriage_segment(line: &str) -> &str {
    line.rsplit('\r').find(|segment| !segment.trim().is_empty()).unwrap_or("")
}

fn shorten_long_line(line: &str) -> String {
    let total = line.chars().count();
    if total <= MAX_LINE_CHARS {
        return line.to_string();
    }
    let head: String = line.chars().take(LINE_KEEP_HEAD).collect();
    let tail: String = line.chars().skip(total - LINE_KEEP_TAIL).collect();
    let omitted = total - LINE_KEEP_HEAD - LINE_KEEP_TAIL;
    format!("{head}[…{omitted} chars]{tail}")
}

fn push_run(out: &mut Vec<String>, line: String, count: usize) {
    if count > 1 {
        out.push(format!("{line}  (×{count})"));
    } else {
        out.push(line);
    }
}

pub(super) fn distill(text: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut previous: Option<String> = None;
    let mut run = 0usize;
    let mut blank_streak = 0usize;

    for raw in text.lines() {
        let line = last_carriage_segment(raw).trim_end();
        if line.is_empty() {
            blank_streak += 1;
            // Em branco consecutivos viram um só e não entram na contagem de repetição.
            if blank_streak > 1 {
                continue;
            }
        } else {
            blank_streak = 0;
        }
        let line = shorten_long_line(line);
        match previous.as_deref() {
            Some(prev) if prev == line && !line.is_empty() => run += 1,
            _ => {
                if let Some(prev) = previous.take() {
                    push_run(&mut out, prev, run);
                }
                previous = Some(line);
                run = 1;
            }
        }
    }
    if let Some(prev) = previous.take() {
        push_run(&mut out, prev, run);
    }
    out.join("\n")
}

#[cfg(test)]
#[path = "../../../tests/shell_distill_tests.rs"]
mod tests;
