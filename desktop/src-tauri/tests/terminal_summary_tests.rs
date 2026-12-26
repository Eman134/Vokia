use super::{summarize_terminal_output, TERMINAL_OUTPUT_MAX_CHARS};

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
