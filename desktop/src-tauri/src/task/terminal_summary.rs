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
mod tests {
    use super::*;

    fn big_output(lines: usize) -> String {
        (0..lines)
            .map(|index| {
                if index == 300 {
                    "error[E0432]: unresolved import `foo`".to_string()
                } else {
                    format!("   Compiling crate-{index} v0.1.{index}")
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn large_block_keeps_head_tail_and_error_lines() {
        let text = format!("veja o log:\n```\n{}\n```\nfim", big_output(600));
        let summary = summarize_terminal_output(&text);
        assert!(summary.len() < text.len() / 5);
        assert!(summary.starts_with("veja o log:"));
        assert!(summary.ends_with("fim"));
        assert!(summary.contains("error[E0432]"));
        assert!(summary.contains("crate-0 "));
        assert!(summary.contains("crate-599 "));
        assert!(summary.contains("linhas omitidas"));
    }

    #[test]
    fn small_block_and_plain_text_pass_untouched() {
        let text = "```\nls\na\nb\n```\ntexto longo ".repeat(3);
        assert_eq!(summarize_terminal_output(&text), text);
        let plain = "x".repeat(TERMINAL_OUTPUT_MAX_CHARS * 3);
        assert_eq!(summarize_terminal_output(&plain), plain);
    }

    #[test]
    fn unclosed_fence_is_left_alone() {
        let text = format!("```\n{}", big_output(600));
        assert_eq!(summarize_terminal_output(&text), text);
    }
}
