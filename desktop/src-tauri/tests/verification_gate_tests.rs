use std::time::Duration;
use super::{parse_commands, run_gate};

#[test]
fn parse_commands_ignores_empty_and_comments() {
    let parsed = parse_commands(Some("\n# comment\n  npm run typecheck  \n\ncargo test\n"));
    assert_eq!(parsed, vec!["npm run typecheck", "cargo test"]);
}

#[test]
fn run_gate_passes_and_fails_with_tail() {
    let dir = crate::test_dirs::temp_dir();
    let rt = tokio::runtime::Runtime::new().unwrap();

    let skipped = rt.block_on(run_gate(&dir, &[], &[], Duration::from_secs(5), 3));
    assert!(skipped.passed && skipped.skipped);

    let ok = rt.block_on(run_gate(
        &dir,
        &["echo gate-ok".to_string()],
        &[],
        Duration::from_secs(5),
        3,
    ));
    assert!(ok.passed && !ok.skipped);
    assert_eq!(ok.results.len(), 1);
    assert!(ok.summary.contains("echo gate-ok"));

    let fail = rt.block_on(run_gate(
        &dir,
        &["echo first-ok".to_string(), "exit 2".to_string()],
        &[],
        Duration::from_secs(5),
        3,
    ));
    assert!(!fail.passed);
    assert_eq!(fail.results.len(), 2);
    assert!(fail.failure_tail.as_deref().unwrap_or("").contains("exit 2"));
}
