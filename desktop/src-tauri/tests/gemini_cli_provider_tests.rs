use std::fs;
use super::GEMINI_CLI_PTY_DRIVER;
use crate::pty::session_resume::{
    extract_resume_session_id_from_output, new_uuid_v4, session_exists_on_disk,
};

#[test]
fn extracts_gemini_resume_ignoring_latest_and_checks_chat_json() {
    let out = "gemini --resume latest\ngemini -r 9a936d60-d264-4909-b412-3132c33a5917\n";
    assert_eq!(
        extract_resume_session_id_from_output(&GEMINI_CLI_PTY_DRIVER, out).as_deref(),
        Some("9a936d60-d264-4909-b412-3132c33a5917")
    );

    let root = crate::test_dirs::temp_dir().join(format!("vokia-gem-drv-{}", new_uuid_v4().unwrap()));
    let chats = root.join("vokia").join("chats");
    fs::create_dir_all(&chats).unwrap();
    let sid = "eeeeeeee-eeee-4eee-8eee-eeeeeeeeeeee";
    fs::write(chats.join("session-1.json"), format!(r#"{{"sessionId":"{sid}"}}"#)).unwrap();

    assert!(session_exists_on_disk(&GEMINI_CLI_PTY_DRIVER, &[root.clone()], sid, ""));
    let _ = fs::remove_dir_all(&root);
}
