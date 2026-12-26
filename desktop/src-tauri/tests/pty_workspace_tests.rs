use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tauri::Manager;

use super::command_builder::{resolve_provider_command_with_mode, PtySessionMode};
use super::manager::{PtyManager, PtySessionInfo, PtySpawnRequest, PtyWorkspaceStateUpdate};
use super::session_resume::{
    discover_session_id, new_uuid_v4, session_exists_on_disk, snapshot_existing_session_ids,
    PtySessionDriver,
};
use crate::claude::process_started_at_ms;
use crate::commands::pty::{pty_reorder_sessions_exec, pty_write_exec, PtyReorderArgs, PtyWriteArgs};
use crate::i18n::Locale;
use crate::provider_env::ProviderEnvRegistry;
use crate::db::{DbState, PersistedPtySession, PersistedPtyWorkspaceState, LAYOUT_COLUMNS};
use crate::mcp::support::build_app;
use crate::orchestrator::graceful_shutdown;
use crate::providers::claude::{encode_project_dir as encode_claude_project_dir, CLAUDE_PTY_DRIVER};
use crate::providers::{pty_driver_for, ProviderConfig, ProviderProtocol, ProviderRegistry};
use crate::state::AppState;

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-pty-ws-{prefix}-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64
}

fn saved_session(id: &str, position: i64, provider: &str, cli_session_id: Option<&str>) -> PersistedPtySession {
    let ts = now_ms();
    PersistedPtySession {
        id: id.to_string(),
        position,
        provider_id: provider.to_string(),
        model: "sonnet".to_string(),
        effort: None,
        cwd: "C:/Projetos/Vokia".to_string(),
        title: format!("{provider} --model sonnet"),
        live_title: None,
        cli_session_id: cli_session_id.map(ToString::to_string),
        cols: 120,
        rows: 32,
        created_at: ts,
        updated_at: ts,
    }
}

#[test]
fn load_workspace_reports_pending_sessions_and_persists_state_across_restart() {
    let dir = temp_dir("restart");
    let s1 = "pty-11111111-1111-4111-8111-111111111111";
    let s2 = "pty-22222222-2222-4222-8222-222222222222";
    let claude_sid = "aaaaaaaa-aaaa-4aaa-8aaa-aaaaaaaaaaaa";
    let codex_sid = "bbbbbbbb-bbbb-4bbb-8bbb-bbbbbbbbbbbb";

    {
        let app = build_app(&dir);
        let handle = app.handle();
        let db_state = handle.state::<DbState>();
        let db = db_state.require().unwrap();
        let state = handle.state::<AppState>();

        db.upsert_pty_session(&saved_session(s1, 0, "claude", Some(claude_sid)))
            .unwrap();
        db.upsert_pty_session(&saved_session(s2, 1, "codex", Some(codex_sid)))
            .unwrap();

        state
            .pty
            .save_workspace_state(
                handle,
                PtyWorkspaceStateUpdate {
                    workspace_open: Some(true),
                    dock_mode: Some(true),
                    layout_mode: Some(LAYOUT_COLUMNS.to_string()),
                    focused_id: Some(Some(s2.to_string())),
                    zoomed_id: Some(None),
                },
            )
            .unwrap();
        state.pty.set_session_title(handle, s1, "Corrigindo auth").unwrap();

        graceful_shutdown(handle, &state);
    }

    // Reabre o app/banco em nova instância: as sessões continuam salvas para retomada ao reabrir o workspace.
    let app2 = build_app(&dir);
    let handle2 = app2.handle();
    let state2 = handle2.state::<AppState>();
    let snapshot = state2.pty.load_workspace(handle2, true);

    assert!(snapshot.sessions.is_empty(), "processos não devem subir antes da abertura");
    assert_eq!(snapshot.pending_sessions.len(), 2);
    assert_eq!(snapshot.pending_sessions[0].id, s1);
    assert_eq!(
        snapshot.pending_sessions[0].cli_session_id.as_deref(),
        Some(claude_sid)
    );
    assert_eq!(
        snapshot.pending_sessions[0].live_title.as_deref(),
        Some("Corrigindo auth")
    );
    assert_eq!(snapshot.pending_sessions[1].id, s2);
    assert_eq!(
        snapshot.pending_sessions[1].cli_session_id.as_deref(),
        Some(codex_sid)
    );
    assert!(snapshot.state.workspace_open);
    assert!(snapshot.state.dock_mode);
    assert_eq!(snapshot.state.layout_mode, LAYOUT_COLUMNS);
    assert_eq!(snapshot.state.focused_id.as_deref(), Some(s2));

    // Fechar um painel salvo (`kill`) remove apenas ele do banco.
    state2.pty.kill(handle2, s1).unwrap();
    let after_kill = state2.pty.load_workspace(handle2, false);
    assert_eq!(after_kill.pending_sessions.len(), 1);
    assert_eq!(after_kill.pending_sessions[0].id, s2);

    // Fechar o último fecha o workspace automaticamente.
    state2.pty.kill(handle2, s2).unwrap();
    let after_last = state2.pty.load_workspace(handle2, false);
    assert!(after_last.pending_sessions.is_empty());
    assert!(!after_last.state.workspace_open);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn load_workspace_resets_empty_workspace_open_flag() {
    let dir = temp_dir("empty-open");
    let app = build_app(&dir);
    let handle = app.handle();
    let db_state = handle.state::<DbState>();
    let db = db_state.require().unwrap();
    db.save_pty_workspace_state(&PersistedPtyWorkspaceState {
        workspace_open: true,
        dock_mode: true,
        ..Default::default()
    })
    .unwrap();

    let snapshot = PtyManager::default().load_workspace(handle, false);
    assert!(snapshot.pending_sessions.is_empty());
    assert!(!snapshot.state.workspace_open);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reorder_sessions_persists_new_order_across_restart() {
    let dir = temp_dir("reorder");
    let s1 = "pty-11111111-1111-4111-8111-111111111111";
    let s2 = "pty-22222222-2222-4222-8222-222222222222";
    let s3 = "pty-33333333-3333-4333-8333-333333333333";

    {
        let app = build_app(&dir);
        let handle = app.handle();
        let db_state = handle.state::<DbState>();
        let db = db_state.require().unwrap();
        let state = handle.state::<AppState>();

        db.upsert_pty_session(&saved_session(s1, 0, "claude", None)).unwrap();
        db.upsert_pty_session(&saved_session(s2, 1, "codex", None)).unwrap();
        db.upsert_pty_session(&saved_session(s3, 2, "claude", None)).unwrap();

        pty_reorder_sessions_exec(
            handle,
            PtyReorderArgs {
                ordered_ids: vec![s3.to_string(), s1.to_string()],
            },
        )
        .unwrap();

        graceful_shutdown(handle, &state);
    }

    let app2 = build_app(&dir);
    let handle2 = app2.handle();
    let snapshot = handle2.state::<AppState>().pty.load_workspace(handle2, false);
    let ids: Vec<&str> = snapshot.pending_sessions.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, vec![s3, s1, s2]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn custom_wrapper_avoids_outer_resume_while_direct_cli_receives_resume() {
    let registry = ProviderRegistry::seeded();
    let base_claude = registry.get("claude").unwrap();
    let custom_direct = ProviderConfig {
        id: "claude-work".to_string(),
        default_command: "claude --dangerously-skip-permissions".to_string(),
        ..base_claude.clone()
    };
    let custom_shell_wrapper = ProviderConfig {
        id: "claude-wrapped".to_string(),
        default_command: "pwsh -c claude".to_string(),
        protocol: ProviderProtocol::GenericCli,
        ..base_claude
    };

    let sid = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
    let direct = resolve_provider_command_with_mode(
        &custom_direct,
        Some("opus"),
        None,
        None,
        PtySessionMode::Resume { session_id: sid },
    );
    assert!(direct.resumed);
    assert_eq!(
        direct.args,
        vec!["--dangerously-skip-permissions", "--model", "opus", "--resume", sid]
    );

    assert!(!pty_driver_for(&custom_shell_wrapper, "pwsh").supports_session_resume());
    let wrapped = resolve_provider_command_with_mode(
        &custom_shell_wrapper,
        Some("opus"),
        None,
        None,
        PtySessionMode::Resume { session_id: sid },
    );
    assert!(!wrapped.resumed);
    assert!(!wrapped.args.contains(&"--resume".to_string()));
}

#[test]
fn multi_pane_same_cwd_disambiguates_and_skips_missing_sessions_before_resume() {
    let root = temp_dir("multi");
    let cwd = root.join("Repo");
    fs::create_dir_all(&cwd).unwrap();
    let cwd_str = cwd.to_string_lossy().to_string();

    let claude_dir = root
        .join("claude_projects")
        .join(encode_claude_project_dir(&cwd_str));
    fs::create_dir_all(&claude_dir).unwrap();

    let roots = vec![root.join("claude_projects")];

    // Painel 1 abriu e nunca enviou mensagem: arquivo não existe no disco -> não deve passar --resume.
    let empty_id = new_uuid_v4().unwrap();
    assert!(!session_exists_on_disk(
        &CLAUDE_PTY_DRIVER,
        &roots,
        &empty_id,
        &cwd_str
    ));

    // Dois painéis no mesmo cwd iniciam em sequência e geram arquivos separados.
    let pre_1 = snapshot_existing_session_ids(&CLAUDE_PTY_DRIVER, &roots, &cwd_str);
    let t1 = now_ms();
    let id1 = new_uuid_v4().unwrap();
    fs::write(claude_dir.join(format!("{id1}.jsonl")), "{\"type\":\"user\"}\n").unwrap();

    let mut claimed = HashSet::new();
    let found1 = discover_session_id(
        &CLAUDE_PTY_DRIVER,
        &roots,
        &cwd_str,
        t1,
        &pre_1,
        &claimed,
    )
    .unwrap();
    assert_eq!(found1, id1);
    claimed.insert(found1);

    let t2 = now_ms();
    let id2 = new_uuid_v4().unwrap();
    fs::write(claude_dir.join(format!("{id2}.jsonl")), "{\"type\":\"user\"}\n").unwrap();
    let found2 = discover_session_id(
        &CLAUDE_PTY_DRIVER,
        &roots,
        &cwd_str,
        t2,
        &pre_1,
        &claimed,
    )
    .unwrap();
    assert_eq!(found2, id2);

    // Garante que roots vazio de env não explode.
    let _ = CLAUDE_PTY_DRIVER.storage_roots(&BTreeMap::new());
    let _ = fs::remove_dir_all(&root);
}

/// Um `claude.exe` falso (cópia do `cmd.exe`) dá ao terminal um processo real, com PID, sem gastar tokens.
#[cfg(windows)]
struct FakeClaudeTerminal {
    dir: PathBuf,
    config_dir: PathBuf,
    transcripts: PathBuf,
    app: tauri::App,
    spawned: PtySessionInfo,
}

#[cfg(windows)]
impl FakeClaudeTerminal {
    fn open(name: &str) -> Self {
        let dir = temp_dir(name);
        let config_dir = dir.join("claude-config");
        let cwd = dir.join("project");
        let transcripts = config_dir
            .join("projects")
            .join(encode_claude_project_dir(&cwd.to_string_lossy()));
        fs::create_dir_all(&cwd).unwrap();
        fs::create_dir_all(&transcripts).unwrap();
        fs::create_dir_all(config_dir.join("sessions")).unwrap();
        let fake_claude = dir.join("claude.exe");
        fs::copy(std::env::var("ComSpec").unwrap(), &fake_claude).unwrap();

        let provider_id = format!("claude-{name}");
        let app = build_app(&dir);
        let providers = app.state::<ProviderRegistry>();
        providers
            .save_provider(ProviderConfig {
                id: provider_id.clone(),
                default_command: fake_claude.to_string_lossy().replace('\\', "/"),
                ..providers.get("claude").unwrap()
            })
            .unwrap();
        ProviderEnvRegistry::in_memory()
            .set_var(Locale::PtBr, &provider_id, "CLAUDE_CONFIG_DIR", &config_dir.to_string_lossy(), false)
            .unwrap();

        let request = PtySpawnRequest {
            provider_id,
            model: None,
            effort: None,
            cwd: Some(cwd.to_string_lossy().to_string()),
            cols: None,
            rows: None,
            title: None,
            command: None,
        };
        let spawned = app.state::<AppState>().pty.spawn(app.handle(), &providers, request, None).unwrap();
        drop(providers);
        let terminal = Self { dir, config_dir, transcripts, app, spawned };
        // O ConPTY pergunta a posição do cursor e só libera o programa depois da resposta, que em uso vem do xterm.
        std::thread::sleep(Duration::from_millis(300));
        terminal.type_text("\x1b[1;1R");
        terminal
    }

    fn pty(&self) -> &PtyManager {
        &self.app.state::<AppState>().inner().pty
    }

    fn current(&self) -> PtySessionInfo {
        self.pty().list_raw(false).remove(0)
    }

    fn write_transcript(&self, lines: &str) {
        let id = self.spawned.cli_session_id.as_deref().unwrap();
        fs::write(self.transcripts.join(format!("{id}.jsonl")), lines).unwrap();
        std::thread::sleep(Duration::from_millis(50));
    }

    fn type_text(&self, data: &str) {
        pty_write_exec(self.app.handle(), PtyWriteArgs { id: self.spawned.id.clone(), data: data.to_string() }).unwrap();
        std::thread::sleep(Duration::from_millis(50));
    }

    fn sweep(&self) -> bool {
        self.pty().hibernate_idle(self.app.handle(), Duration::ZERO);
        self.current().hibernated
    }
}

#[cfg(windows)]
impl Drop for FakeClaudeTerminal {
    fn drop(&mut self) {
        self.pty().kill_all();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[cfg(windows)]
#[test]
fn terminal_keeps_its_own_claude_session_when_others_write_in_the_same_folder() {
    let terminal = FakeClaudeTerminal::open("own-session");
    let own_id = terminal.spawned.cli_session_id.clone().unwrap();
    let tracked_id = || {
        terminal.pty().refresh_session_ids(terminal.app.handle());
        terminal.current().cli_session_id.unwrap()
    };

    let foreign_id = new_uuid_v4().unwrap();
    fs::write(terminal.transcripts.join(format!("{foreign_id}.jsonl")), "{}\n").unwrap();
    assert_eq!(tracked_id(), own_id, "sessão de outro processo foi adotada");

    // O usuário troca de conversa dentro do próprio terminal (`/clear`, `/resume`).
    let switched_id = new_uuid_v4().unwrap();
    let pid = terminal.spawned.pid.unwrap();
    fs::write(
        terminal.config_dir.join("sessions").join(format!("{pid}.json")),
        serde_json::json!({ "pid": pid, "sessionId": switched_id, "startedAt": now_ms() }).to_string(),
    )
    .unwrap();
    assert_eq!(tracked_id(), switched_id, "troca de conversa no terminal não foi seguida");
}

#[cfg(windows)]
const FINISHED_TURN: &str = concat!(
    r#"{"type":"user","message":{"content":"oi"}}"#, "\n",
    r#"{"type":"assistant","message":{"stop_reason":"end_turn","content":[{"type":"text","text":"ok"}]}}"#, "\n",
);
#[cfg(windows)]
const RUNNING_TURN: &str = concat!(r#"{"type":"user","message":{"content":"oi"}}"#, "\n");

// Falhas possíveis: hibernar com turno aberto, rascunho, terminal fixado ou limite não vencido; processo sobrar vivo;
// o terminal voltar sem a conversa; resposta automática do xterm acordar o terminal sozinha.
#[cfg(windows)]
#[test]
fn idle_terminal_hibernates_and_typing_brings_the_same_session_back() {
    let terminal = FakeClaudeTerminal::open("hibernate");
    let first_pid = terminal.spawned.pid.unwrap();
    assert!(terminal.spawned.can_hibernate);
    assert!(!terminal.sweep(), "sem conversa gravada não há o que retomar");

    terminal.write_transcript(RUNNING_TURN);
    assert!(!terminal.sweep(), "turno em andamento");

    terminal.write_transcript(FINISHED_TURN);
    terminal.type_text("rascunho");
    assert!(!terminal.sweep(), "texto digitado e não enviado se perderia");
    terminal.type_text("\x03");

    terminal.pty().set_keep_awake(terminal.app.handle(), &terminal.spawned.id, true).unwrap();
    assert!(!terminal.sweep(), "terminal fixado");
    terminal.pty().set_keep_awake(terminal.app.handle(), &terminal.spawned.id, false).unwrap();

    terminal.pty().hibernate_idle(terminal.app.handle(), Duration::from_secs(60));
    assert!(!terminal.current().hibernated, "prazo ainda não venceu");

    assert!(terminal.sweep());
    let asleep = terminal.current();
    assert!(!asleep.alive && asleep.pid.is_none());
    let deadline = Instant::now() + Duration::from_secs(10);
    let still_running = || process_started_at_ms(first_pid).is_some();
    while still_running() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!still_running(), "o processo ou a leitura do terminal hibernado continuou aberta");

    terminal.type_text("\x1b[O");
    assert!(terminal.current().hibernated, "perder o foco não é uso");

    terminal.type_text("o");
    let awake = terminal.current();
    assert!(awake.alive && awake.resumed && !awake.hibernated);
    assert_eq!(awake.id, terminal.spawned.id);
    assert_eq!(awake.cli_session_id, terminal.spawned.cli_session_id);
    assert!(awake.command.contains("--resume"), "{}", awake.command);
}

// Um servidor de desenvolvimento aberto pelo agente não pode cair junto com o terminal.
#[cfg(windows)]
#[test]
fn terminal_with_a_program_still_running_does_not_hibernate() {
    let terminal = FakeClaudeTerminal::open("busy-child");
    terminal.write_transcript(FINISHED_TURN);
    // Filhos dos primeiros 20 s contam como servidores MCP da própria CLI.
    std::thread::sleep(Duration::from_secs(21));
    terminal.type_text("ping -n 60 127.0.0.1\r");
    std::thread::sleep(Duration::from_secs(1));
    assert!(!terminal.sweep());
}

// Sem fechar o console, a leitura nunca termina: cada terminal encerrado deixaria uma thread e um conhost para trás.
#[cfg(windows)]
#[test]
fn closed_terminal_releases_its_process_and_console() {
    let terminal = FakeClaudeTerminal::open("close");
    let pid = terminal.spawned.pid.unwrap();
    terminal.pty().kill(terminal.app.handle(), &terminal.spawned.id).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while process_started_at_ms(pid).is_some() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(process_started_at_ms(pid).is_none());
}

#[cfg(windows)]
#[test]
fn program_that_exits_by_itself_marks_the_terminal_as_ended() {
    let terminal = FakeClaudeTerminal::open("exit");
    terminal.type_text("exit\r");
    let deadline = Instant::now() + Duration::from_secs(10);
    while terminal.current().alive && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(100));
    }
    let ended = terminal.current();
    assert!(!ended.alive && !ended.hibernated);
}
