use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use portable_pty::{native_pty_system, Child, MasterPty, PtySize};
use tauri::AppHandle;

use crate::db::PersistedPtySession;
use crate::i18n::{self, locale_from_app, Locale};
use crate::provider_env;
use crate::providers::ProviderRegistry;
use crate::silent_process::lower_priority;

use super::output_pump::OutputPump;
use super::output_stream::OutputStream;
use super::registry::PtyManager;
use super::session::{clamp_size, now_ms, with_app_db, PtyRuntime, PtySession, PtySessionInfo, PtySessionMeta, DEFAULT_COLS, DEFAULT_ROWS};
use super::super::command_builder::{
    build_pty_command, parse_provider_program, resolve_custom_command,
    resolve_provider_command_with_driver, resolve_shell_command,
    PtySessionMode, ResolvedPtyCommand, SHELL_PROVIDER_ID,
};
use super::super::session_resume::{
    new_uuid_v4, resolve_driver, session_exists_on_disk, snapshot_existing_session_ids,
};

pub(super) struct SlotLaunchSpec {
    pub(super) id: String,
    pub(super) position: i64,
    pub(super) provider_id: String,
    pub(super) model: Option<String>,
    pub(super) effort: Option<String>,
    pub(super) cwd: Option<String>,
    pub(super) cols: Option<u16>,
    pub(super) rows: Option<u16>,
    pub(super) title: Option<String>,
    pub(super) command: Option<String>,
    pub(super) live_title: Option<String>,
    pub(super) candidate_cli_session_id: Option<String>,
    pub(super) created_at: u64,
    pub(super) fallback_attempted: bool,
}

impl SlotLaunchSpec {
    pub(super) fn from_persisted(saved: &PersistedPtySession) -> Self {
        Self {
            id: saved.id.clone(),
            position: saved.position,
            provider_id: saved.provider_id.clone(),
            model: (!saved.model.trim().is_empty()).then(|| saved.model.clone()),
            effort: saved.effort.clone(),
            cwd: (!saved.cwd.trim().is_empty()).then(|| saved.cwd.clone()),
            cols: Some(saved.cols),
            rows: Some(saved.rows),
            title: (!saved.title.trim().is_empty()).then(|| saved.title.clone()),
            command: None,
            live_title: saved.live_title.clone(),
            candidate_cli_session_id: saved.cli_session_id.clone(),
            created_at: saved.created_at,
            fallback_attempted: false,
        }
    }
}

impl PtyManager {
    pub(super) fn spawn_slot(
        &self,
        app: &AppHandle,
        providers: &ProviderRegistry,
        spec: SlotLaunchSpec,
        initial_context: Option<&str>,
        reuse_session: Option<Arc<PtySession>>,
    ) -> Result<Arc<PtySession>, String> {
        let cwd_trim = spec.cwd.as_deref().map(str::trim).unwrap_or("");
        let cwd_path = (!cwd_trim.is_empty()).then(|| PathBuf::from(cwd_trim));
        let cwd_display = cwd_path.as_ref().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
        let locale = locale_from_app(app);
        let (resolved, storage_roots) = self.resolve_command(locale, providers, &spec, &cwd_display, initial_context)?;
        let pre_existing_ids = match (resolved.session_driver, resolved.resumed) {
            (Some(driver), false) => snapshot_existing_session_ids(driver, &storage_roots, &cwd_display),
            _ => HashSet::new(),
        };
        let (cols, rows) = clamp_size(spec.cols.unwrap_or(DEFAULT_COLS), spec.rows.unwrap_or(DEFAULT_ROWS));
        let opened = open_pty(locale, &resolved, cwd_path.as_deref(), cols, rows)?;
        // O shell é do usuário; os demais terminais são agentes.
        if let Some(pid) = opened.pid.filter(|_| !spec.provider_id.eq_ignore_ascii_case(SHELL_PROVIDER_ID)) {
            lower_priority(pid);
        }

        let spawned_at_ms = now_ms();
        let generation = self.next_generation.fetch_add(1, Ordering::SeqCst);
        let title = spec
            .title
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| resolved.display_command.clone());
        let info = PtySessionInfo {
            id: spec.id.clone(),
            provider_id: spec.provider_id,
            provider_label: resolved.provider_label,
            model: resolved.model_label,
            effort: spec.effort.filter(|e| !e.trim().is_empty()),
            command: resolved.display_command,
            title,
            live_title: spec.live_title,
            cwd: cwd_display,
            cols,
            rows,
            pid: opened.pid,
            alive: true,
            exit_code: None,
            created_at: spec.created_at,
            cli_session_id: resolved.cli_session_id,
            resumed: resolved.resumed,
            resumable: resolved.session_driver.is_some_and(|d| d.supports_session_resume()),
            hibernated: false,
            can_hibernate: resolved.session_driver.is_some_and(|d| d.supports_hibernation()),
            keep_awake: false,
            replay_base64: None,
        };
        let runtime = Arc::new(PtyRuntime {
            master: Mutex::new(Some(opened.master)),
            writer: Mutex::new(opened.writer),
            killer: Mutex::new(opened.child.clone_killer()),
            alive: Arc::new(AtomicBool::new(true)),
            exit_code: Arc::new(Mutex::new(None)),
            spawned_at_ms,
            generation,
            fallback_attempted: spec.fallback_attempted,
            pre_existing_ids,
        });
        let meta = PtySessionMeta {
            info,
            position: spec.position,
            session_driver: resolved.session_driver,
            storage_roots,
            updated_at: spawned_at_ms,
            launch_command: spec.command,
        };
        let session = match reuse_session {
            Some(existing) => {
                existing.adopt_runtime(meta, Arc::clone(&runtime));
                existing
            }
            None => {
                let keep_awake = with_app_db(app, |db| db.terminals_kept_awake().unwrap_or_default())
                    .is_some_and(|kept| kept.contains(&spec.id));
                self.register_session(&spec.id, meta, Arc::clone(&runtime), keep_awake)
            }
        };
        OutputPump {
            app: app.clone(),
            session: Arc::clone(&session),
            runtime,
            session_id: spec.id,
            was_resumed: resolved.resumed,
        }
        .start(opened.reader, opened.child)?;
        Ok(session)
    }

    // Sessão gravada que ainda existe no disco do CLI é retomada; senão abre nova, já com id próprio quando o CLI aceita.
    fn resolve_command(
        &self,
        locale: Locale,
        providers: &ProviderRegistry,
        spec: &SlotLaunchSpec,
        cwd_display: &str,
        initial_context: Option<&str>,
    ) -> Result<(ResolvedPtyCommand, Vec<PathBuf>), String> {
        if spec.provider_id.eq_ignore_ascii_case(SHELL_PROVIDER_ID) {
            let resolved = match spec.command.as_deref() {
                Some(command) => resolve_custom_command(locale, command)?,
                None => resolve_shell_command(),
            };
            return Ok((resolved, Vec::new()));
        }
        if spec.command.is_some() {
            return Err(i18n::text(locale, "pty.commandNeedsShell").to_string());
        }
        let config = providers
            .get(&spec.provider_id)
            .map_err(|e| {
                i18n::format(locale, "pty.invalidProvider", &[("provider", &spec.provider_id), ("error", &e.to_string())])
            })?;
        let (program, _) = parse_provider_program(&config);
        let driver = resolve_driver(self.drivers, self.fallback_driver, &config.id, config.protocol, &program);
        let roots = driver.storage_roots(&provider_env::global_provider_env_map(&config.id));
        let resume_id = spec
            .candidate_cli_session_id
            .as_deref()
            .filter(|candidate| session_exists_on_disk(driver, &roots, candidate, cwd_display));
        let fresh_id = match resume_id {
            None if driver.supports_preassigned_session_id() => new_uuid_v4().ok(),
            _ => None,
        };
        let mode = match resume_id {
            Some(session_id) => PtySessionMode::Resume { session_id },
            None => PtySessionMode::Fresh { assigned_session_id: fresh_id.as_deref() },
        };
        let resolved = resolve_provider_command_with_driver(
            &config,
            driver,
            spec.model.as_deref(),
            spec.effort.as_deref(),
            initial_context,
            mode,
        );
        Ok((resolved, roots))
    }

    fn register_session(&self, id: &str, meta: PtySessionMeta, runtime: Arc<PtyRuntime>, keep_awake: bool) -> Arc<PtySession> {
        let created = Arc::new(PtySession {
            id: id.to_string(),
            meta: Mutex::new(meta),
            runtime: Mutex::new(Some(runtime)),
            output: OutputStream::default(),
            hibernated: AtomicBool::new(false),
            keep_awake: AtomicBool::new(keep_awake),
            last_input_ms: AtomicU64::new(0),
            has_draft: AtomicBool::new(false),
        });
        let mut map = self.sessions.lock().unwrap_or_else(PoisonError::into_inner);
        map.insert(id.to_string(), Arc::clone(&created));
        created
    }
}

impl PtySession {
    // Reaproveita o slot (mesmo id e replay) e encerra o processo anterior antes de trocar o runtime.
    fn adopt_runtime(&self, meta: PtySessionMeta, runtime: Arc<PtyRuntime>) {
        {
            let mut current = self.meta.lock().unwrap_or_else(PoisonError::into_inner);
            current.info = meta.info;
            current.session_driver = meta.session_driver;
            current.storage_roots = meta.storage_roots;
            current.updated_at = meta.updated_at;
            current.launch_command = meta.launch_command;
        }
        let mut slot = self.runtime.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(old) = slot.take() {
            std::thread::spawn(move || old.close());
        }
        *slot = Some(runtime);
        self.hibernated.store(false, Ordering::SeqCst);
        self.has_draft.store(false, Ordering::SeqCst);
    }
}

struct OpenedPty {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn std::io::Write + Send>,
    reader: Box<dyn Read + Send>,
    child: Box<dyn Child + Send + Sync>,
    pid: Option<u32>,
}

fn open_pty(
    locale: Locale,
    resolved: &ResolvedPtyCommand,
    cwd: Option<&Path>,
    cols: u16,
    rows: u16,
) -> Result<OpenedPty, String> {
    let failed = |key: &str, error: String| i18n::format(locale, key, &[("error", &error)]);
    let pair = native_pty_system()
        .openpty(PtySize { rows, cols, pixel_width: 0, pixel_height: 0 })
        .map_err(|e| failed("pty.openFailed", e.to_string()))?;
    let child = pair
        .slave
        .spawn_command(build_pty_command(resolved, cwd))
        .map_err(|e| {
            i18n::format(locale, "pty.startFailed", &[("command", &resolved.display_command), ("error", &e.to_string())])
        })?;
    let pid = child.process_id();
    let reader = pair.master.try_clone_reader().map_err(|e| failed("pty.readOpenFailed", e.to_string()))?;
    let writer = pair.master.take_writer().map_err(|e| failed("pty.writeOpenFailed", e.to_string()))?;
    drop(pair.slave);
    Ok(OpenedPty { master: pair.master, writer, reader, child, pid })
}
