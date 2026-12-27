use super::{guard_step, guard_task, LogFile, LOG_FILE, MAX_LOG_BYTES, PREVIOUS_LOG_FILE};

#[test]
fn log_cheio_vira_o_arquivo_anterior_e_recomeca() {
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-log-{}", std::process::id()));
    let mut log = LogFile::open(&dir).expect("abrir log");
    log.append("primeira\n").expect("gravar");
    log.written = MAX_LOG_BYTES;
    log.append("depois\n").expect("gravar após rotação");
    assert_eq!(std::fs::read_to_string(dir.join(PREVIOUS_LOG_FILE)).unwrap(), "primeira\n");
    assert_eq!(std::fs::read_to_string(dir.join(LOG_FILE)).unwrap(), "depois\n");
    drop(log);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn panico_em_uma_rodada_nao_derruba_quem_chama() {
    guard_step("teste", || panic!("rodada quebrada"));
    tauri::async_runtime::block_on(guard_task("teste", async { panic!("rodada quebrada") }));
}
