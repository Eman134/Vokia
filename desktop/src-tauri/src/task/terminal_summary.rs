const FENCE: &str = "```";
const FENCE_LEN: usize = FENCE.len();
const BYTES_PER_KB: usize = 1024;
pub const TERMINAL_OUTPUT_MAX_CHARS: usize = 4_000;
const HEAD_LINES: usize = 8;
const TAIL_LINES: usize = 8;
const KEPT_PROBLEM_LINES: usize = 12;
const PROBLEM_MARKERS: [&str; 8] = ["error", "erro", "failed", "falha", "panic", "warning", "exception", "fatal"];

// Saída de terminal colada num bloco ``` vira início, fim e as linhas de problema; o texto fora do bloco e blocos pequenos passam intactos.
pub fn summarize_terminal_output(text: &str) -> String {
    let mut summarized = String::with_capacity(text.len().min(TERMINAL_OUTPUT_MAX_CHARS * 2));
    let mut rest = text;
    while let Some(start) = rest.find(FENCE) {
        let after_open = &rest[start + FENCE_LEN..];
        let Some(end) = after_open.find(FENCE) else {
            break;
        };
        summarized.push_str(&rest[..start]);
        summarized.push_str(FENCE);
        summarized.push_str(&summarize_block(&after_open[..end]));
        summarized.push_str(FENCE);
        rest = &after_open[end + FENCE_LEN..];
    }
    summarized.push_str(rest);
    summarized
}

fn summarize_block(block: &str) -> String {
    if block.chars().count() <= TERMINAL_OUTPUT_MAX_CHARS {
        return block.to_string();
    }
    let lines: Vec<&str> = block.lines().collect();
    if lines.len() <= HEAD_LINES + TAIL_LINES {
        return block.to_string();
    }
    let tail_start = lines.len() - TAIL_LINES;
    let problems: Vec<&str> = lines[HEAD_LINES..tail_start]
        .iter()
        .copied()
        .filter(|line| {
            let lower = line.to_lowercase();
            PROBLEM_MARKERS.iter().any(|marker| lower.contains(marker))
        })
        .take(KEPT_PROBLEM_LINES)
        .collect();
    let omitted = tail_start - HEAD_LINES - problems.len();
    let mut summary: Vec<String> = lines[..HEAD_LINES].iter().map(|line| (*line).to_string()).collect();
    summary.push(format!(
        "[saída de terminal compactada: {omitted} linhas omitidas de {} KB; linhas com erro mantidas]",
        block.len() / BYTES_PER_KB
    ));
    summary.extend(problems.iter().map(|line| (*line).to_string()));
    summary.extend(lines[tail_start..].iter().map(|line| (*line).to_string()));
    summary.join("\n")
}

#[cfg(test)]
#[path = "../../tests/terminal_summary_tests.rs"]
mod tests;
