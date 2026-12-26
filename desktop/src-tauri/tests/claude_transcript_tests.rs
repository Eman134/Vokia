use super::is_settled;

const ASKED: &str = r#"{"type":"user","message":{"content":"oi"}}"#;
const ANSWERED: &str = r#"{"type":"assistant","message":{"stop_reason":"end_turn","content":[{"type":"text","text":"ok"}]}}"#;
const CALLED: &str = r#"{"type":"assistant","message":{"stop_reason":"tool_use","content":[{"type":"tool_use","name":"Bash","input":{}}]}}"#;
const LOOPED: &str = r#"{"type":"assistant","message":{"stop_reason":"tool_use","content":[{"type":"tool_use","name":"ScheduleWakeup","input":{}}]}}"#;
const BACKGROUND: &str = r#"{"type":"assistant","message":{"stop_reason":"tool_use","content":[{"type":"tool_use","name":"Bash","input":{"run_in_background":true}}]}}"#;
const RECURRING: &str = r#"{"type":"assistant","message":{"stop_reason":"tool_use","content":[{"type":"tool_use","name":"CronCreate","input":{}}]}}"#;
const TOOL_RESULT: &str = r#"{"type":"user","message":{"content":[{"type":"tool_result","content":"x"}]}}"#;
const INTERRUPTED: &str = r#"{"type":"user","message":{"content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#;
const LOCAL: &str = r#"{"type":"user","message":{"content":"<command-name>/model</command-name>"}}"#;
const NOISE: &str = r#"{"type":"last-prompt"}"#;
const SUBAGENT: &str = r#"{"type":"assistant","isSidechain":true,"message":{"stop_reason":"end_turn","content":[]}}"#;

// Falhas possíveis: fechar com permissão pendente, no meio do turno, com /loop agendado ou comando em segundo plano;
// ou nunca fechar por causa das linhas de metadados que vêm depois da resposta.
#[test]
fn only_a_finished_turn_with_nothing_scheduled_is_settled() {
    let cases: &[(&[&str], bool)] = &[
        (&[ASKED, ANSWERED, NOISE], true),
        (&[ASKED, ANSWERED, LOCAL], true),
        (&[ASKED, INTERRUPTED], true),
        (&[ASKED], false),
        (&[ASKED, CALLED, NOISE], false),
        (&[ASKED, CALLED, TOOL_RESULT], false),
        (&[ASKED, CALLED, SUBAGENT], false),
        (&[ASKED, LOOPED, TOOL_RESULT, ANSWERED], false),
        (&[ASKED, BACKGROUND, TOOL_RESULT, ANSWERED], false),
        (&[ASKED, RECURRING, TOOL_RESULT, ANSWERED], false),
        (&[NOISE], false),
    ];
    let path = std::env::temp_dir().join(format!("vokia-transcript-{}.jsonl", std::process::id()));
    for (lines, expected) in cases {
        std::fs::write(&path, lines.join("\n")).unwrap();
        assert_eq!(is_settled(&path), *expected, "{lines:?}");
    }
    std::fs::remove_file(&path).unwrap();
    assert!(!is_settled(&path));
}
