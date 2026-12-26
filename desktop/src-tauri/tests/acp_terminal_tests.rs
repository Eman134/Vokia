use std::path::PathBuf;
use serde_json::json;
use tokio::sync::mpsc;
use super::{wait_for_terminal_exit, AcpTerminalManager};

#[tokio::test]
async fn acp_terminal_create_output_wait_and_release() {
    let (tx, mut rx) = mpsc::unbounded_channel();
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let mut mgr = AcpTerminalManager::new(cwd, tx);

    #[cfg(windows)]
    let params = json!({ "command": "cmd", "args": ["/C", "echo hello-acp-terminal"] });
    #[cfg(not(windows))]
    let params = json!({ "command": "sh", "args": ["-c", "echo hello-acp-terminal"] });

    let created = mgr.create(&params).expect("terminal/create deve funcionar");
    let term_id = created["terminalId"]
        .as_str()
        .expect("terminalId")
        .to_string();

    let (buf, notify) = mgr
        .wait_target(&json!({ "terminalId": term_id }))
        .expect("wait_target");
    let exit = wait_for_terminal_exit(buf, notify).await;
    assert_eq!(exit["exitCode"].as_i64(), Some(0));

    let out = mgr
        .output(&json!({ "terminalId": term_id }))
        .expect("output");
    assert!(out["output"]
        .as_str()
        .unwrap_or("")
        .contains("hello-acp-terminal"));

    // Deve ter emitido ao menos uma atualização para o canal de live output.
    let mut saw_output = false;
    while let Ok(upd) = rx.try_recv() {
        if upd.terminal_id == term_id && upd.tail_output.contains("hello-acp-terminal") {
            saw_output = true;
        }
    }
    assert!(saw_output);

    mgr.release(&json!({ "terminalId": term_id }))
        .expect("release");
    assert!(mgr.output(&json!({ "terminalId": term_id })).is_err());
}
