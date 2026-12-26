use super::build_stdin_content;

#[test]
fn opencode_resume_omits_role_and_fresh_includes_role() {
    let fresh = build_stdin_content("Você é dev.", "Nova tarefa", None);
    assert_eq!(fresh, "Você é dev.\n\nNova tarefa");

    let resumed = build_stdin_content("Você é dev.", "Nova tarefa", Some("ses_123"));
    assert_eq!(resumed, "Nova tarefa");
}
