use std::fs;
use super::{encode_project_dir, CLAUDE_PTY_DRIVER};
use std::collections::HashSet;
use std::time::{SystemTime, UNIX_EPOCH};
use crate::pty::session_resume::{
    discover_session_id, extract_resume_session_id_from_output, new_uuid_v4,
    session_exists_on_disk, snapshot_existing_session_ids,
};

#[test]
fn extracts_claude_resume_from_output_and_discovers_on_disk() {
    let out = "\x1b[32mResume this session with:\x1b[0m\r\nclaude --resume 572999ed-9684-4648-b55b-5317cbd989d4\r\n";
    assert_eq!(
        extract_resume_session_id_from_output(&CLAUDE_PTY_DRIVER, out).as_deref(),
        Some("572999ed-9684-4648-b55b-5317cbd989d4")
    );

    let root = crate::test_dirs::temp_dir().join(format!("vokia-claude-drv-{}", new_uuid_v4().unwrap()));
    let cwd = root.join("Vokia");
    let cwd_str = cwd.to_string_lossy().to_string();
    let proj = root.join("projects").join(encode_project_dir(&cwd_str));
    fs::create_dir_all(&proj).unwrap();

    let old_id = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    let new_id = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";
    fs::write(proj.join(format!("{old_id}.jsonl")), "{}\n").unwrap();

    let roots = vec![root.join("projects")];
    assert!(session_exists_on_disk(&CLAUDE_PTY_DRIVER, &roots, old_id, &cwd_str));
    assert!(!session_exists_on_disk(&CLAUDE_PTY_DRIVER, &roots, new_id, &cwd_str));

    let pre = snapshot_existing_session_ids(&CLAUDE_PTY_DRIVER, &roots, &cwd_str);
    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
    fs::write(proj.join(format!("{new_id}.jsonl")), "{}\n").unwrap();

    assert_eq!(
        discover_session_id(&CLAUDE_PTY_DRIVER, &roots, &cwd_str, now_ms, &pre, &HashSet::new()).as_deref(),
        Some(new_id)
    );
    let _ = fs::remove_dir_all(&root);
}
