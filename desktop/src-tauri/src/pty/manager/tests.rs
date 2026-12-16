use std::collections::BTreeMap;
use std::io::{Read, Write};

use portable_pty::{native_pty_system, PtySize};

use crate::i18n::Locale;
use crate::pty::command_builder::ResolvedPtyCommand;

use super::registry::PtyManager;
use super::session::{MAX_REPLAY_BYTES, replay_safe_start};
use super::super::command_builder::build_pty_command;

#[test]
fn pty_manager_starts_empty_and_rejects_unknown_session() {
    let manager = PtyManager::default();
    assert!(manager.list_raw(false).is_empty());
    assert!(manager.write(Locale::PtBr, "pty-999", "hi").is_err());
    assert!(!manager.has_live_trackable_sessions());
}

#[test]
#[ignore = "requer sessão desktop interativa para ConPTY no Windows"]
fn spawns_real_pty_process_and_reads_output() {
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .expect("openpty deve funcionar no SO atual");

    #[cfg(windows)]
    let resolved = ResolvedPtyCommand {
        program: "cmd.exe".to_string(),
        args: Vec::new(),
        display_command: "cmd.exe".to_string(),
        provider_label: "cmd".to_string(),
        model_label: "cmd".to_string(),
        env: BTreeMap::new(),
        session_driver: None,
        cli_session_id: None,
        resumed: false,
    };

    #[cfg(not(windows))]
    let resolved = ResolvedPtyCommand {
        program: "/bin/sh".to_string(),
        args: Vec::new(),
        display_command: "sh".to_string(),
        provider_label: "sh".to_string(),
        model_label: "sh".to_string(),
        env: BTreeMap::new(),
        session_driver: None,
        cli_session_id: None,
        resumed: false,
    };

    let cmd = build_pty_command(&resolved, None);
    let mut child = pair
        .slave
        .spawn_command(cmd)
        .expect("subprocesso PTY deve iniciar");
    drop(pair.slave);
    let mut writer = pair.master.take_writer().expect("writer PTY");

    let mut reader = pair.master.try_clone_reader().expect("reader PTY");
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        let mut buf = [0u8; 1024];
        while let Ok(n) = reader.read(&mut buf) {
            if n == 0 {
                break;
            }
            let text = String::from_utf8_lossy(&buf[..n]).to_string();
            let _ = tx.send(text);
        }
    });

    writer
        .write_all(b"echo VOKIA_PTY_OK\r\nexit\r\n")
        .expect("escrever no PTY");
    writer.flush().expect("flush no PTY");

    let mut collected = String::new();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !collected.contains("VOKIA_PTY_OK") {
        let Some(remaining) = deadline.checked_duration_since(std::time::Instant::now()) else {
            break;
        };
        match rx.recv_timeout(remaining) {
            Ok(chunk) => collected.push_str(&chunk),
            Err(_) => break,
        }
    }
    let status = child.wait().expect("aguardar saída do processo PTY");
    assert!(status.success(), "processo PTY deve terminar com sucesso");
    assert!(
        collected.contains("VOKIA_PTY_OK"),
        "saída do PTY deveria conter VOKIA_PTY_OK, recebeu: {collected:?}"
    );
    drop(writer);
    std::mem::forget(pair.master);
}

#[test]
fn replay_safe_start_skips_utf8_continuation_and_wrapped_partial_line() {
    // Simula buffer cortado no meio de um caractere UTF-8 multi-byte ('📁' = F0 9F 93 81).
    let broken = [0x9F, 0x93, 0x81, b'a', b'b'];
    assert_eq!(replay_safe_start(&broken), 3);

    // Quando o ring buffer atingiu MAX_REPLAY_BYTES, avança para depois do primeiro '\n'.
    let mut wrapped = vec![b'x'; MAX_REPLAY_BYTES];
    wrapped[10] = b'\n';
    wrapped[11] = b'y';
    assert_eq!(replay_safe_start(&wrapped), 11);
}
