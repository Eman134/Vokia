use std::error::Error;

use tauri::{App, Manager};

use crate::db::DbState;
use crate::i18n::{self, Locale};
use crate::{agents, attachments, diagnostics, mcp, orchestration, provider_auth, provider_env, providers, roles, shell};

// Agentes antigos só guardam o nome do papel: o papel é cadastrado se faltar e o agente passa a apontar para o id.
fn link_roles_to_agents(role_registry: &roles::RoleRegistry, agents: &agents::AgentRegistry) {
    let Ok(team) = agents.team() else { return };
    if let Err(error) = role_registry.adopt_missing(team.profiles()) {
        crate::diagnostics::log_warn!("[roles] não foi possível cadastrar os papéis em uso: {error}");
        return;
    }
    let id_of_name = |name: &str| role_registry.resolve(None, name).ok().map(|role| role.id);
    if let Err(error) = agents.backfill_role_ids(id_of_name) {
        crate::diagnostics::log_warn!("[roles] não foi possível ligar os agentes aos papéis: {error}");
    }
}

// Antes de copiar o time para os projetos, que herdam o nível de cada agente.
fn fill_missing_tiers(app: &App) {
    let primary = crate::orchestrator::fallback::load_global_active_llm(app.handle()).and_then(|active| active.model_tier);
    tolerate("backfill_tiers", app.state::<agents::AgentRegistry>().backfill_tiers(primary));
    if let Some(db) = app.state::<DbState>().db() {
        tolerate("backfill_project_agent_tiers", db.backfill_project_agent_tiers(primary.unwrap_or_default()));
    }
}

pub(crate) fn setup(app: &mut App) -> Result<(), Box<dyn Error>> {
    let data_dir = app.path().app_data_dir()?;
    diagnostics::start(&app.path().app_log_dir().unwrap_or_else(|_| data_dir.join("logs")));
    let providers = providers::ProviderRegistry::load(&data_dir);
    let provider_env = provider_env::ProviderEnvRegistry::load(&data_dir);
    let agents = agents::AgentRegistry::load(&data_dir);
    let role_registry = roles::RoleRegistry::load(&data_dir, &agents);
    link_roles_to_agents(&role_registry, &agents);
    app.manage(role_registry);
    app.manage(providers);
    app.manage(provider_env);
    app.manage(provider_auth::ProviderLoginManager::default());
    app.manage(agents);
    if let Some(state) = app.try_state::<crate::state::AppState>() {
        let handle = app.handle().clone();
        let codex_command = std::sync::Arc::new(move || {
            handle
                .try_state::<providers::ProviderRegistry>()
                .and_then(|registry| registry.get("codex").ok())
                .map(|provider| provider.default_command)
        });
        crate::usage::readers::register_default_readers(&state.usage, Some(codex_command));
        // Sobrescreve o leitor do Codex para reaproveitar o codex app-server compartilhado quando ativo.
        let handle_rpc = app.handle().clone();
        let shared_codex_reader: crate::usage::OptionalUsageReaderFn =
            std::sync::Arc::new(move || {
                let handle = handle_rpc.clone();
                Box::pin(async move {
                    crate::usage::readers::codex::read_shared_codex_usage(&handle).await
                })
            });
        state
            .usage
            .register_optional_reader("codex", shared_codex_reader);
    }
    app.manage(DbState::open(&data_dir));
    fill_missing_tiers(app);
    restore_persisted_state(app);
    if let Some(db) = app.state::<DbState>().db() {
        tolerate("publish_interrupted_segments", crate::orchestrator::ephemeral_progress::publish_interrupted_segments(db));
    }
    // Um anexo nunca enviado é sobra de rascunho; falha na limpeza não pode impedir o app de abrir.
    if let Some(db) = app.state::<DbState>().db() {
        let _ = attachments::purge_unsent(db, &data_dir);
        let _ = attachments::compact_old_attachments(db, &data_dir, 7);
        register_asset_protocol_scopes(app.handle(), db, &data_dir);
    }
    mcp::clear_stale_configs(&data_dir);
    app.manage(mcp::McpState::start(app.handle().clone()));
    tauri::async_runtime::spawn(crate::orchestrator::restore_flow_queue(
        app.handle().clone(),
    ));
    tauri::async_runtime::spawn(
        crate::orchestrator::ephemeral_runtime::restore_ephemeral_runtime(app.handle().clone()),
    );
    // Depois do MCP e das decisões: os pedidos reapresentados podem abrir turnos. Falha aqui não impede a abertura.
    tolerate("restore_pending", crate::orchestrator::restore_pending(app.handle()));
    crate::orchestrator::spawn_pending_autosave(app.handle().clone());
    crate::orchestrator::spawn_idle_reaper(app.handle().clone());
    crate::orchestrator::spawn_dead_worktree_sweeper(app.handle().clone());
    crate::orchestrator::pr_watch::spawn_watcher(app.handle().clone());
    spawn_ephemeral_cleanup(app.handle().clone());
    crate::pty::manager::spawn_session_tracker(app.handle().clone());
    crate::pty::manager::spawn_hibernation(app.handle().clone());
    crate::silent_process::spawn_quota_recovery();
    tolerate("setup_tray", shell::setup_tray(app));
    #[cfg(target_os = "linux")]
    shell::allow_microphone(app.handle());
    shell::sync_user_attention(app.handle(), false);
    Ok(())
}

// Falha ao restaurar estado salvo é registrada e o app abre assim mesmo; abortar o setup deixaria o usuário sem janela.
fn tolerate<T, E: std::fmt::Display>(step: &str, result: Result<T, E>) -> Option<T> {
    result
        .map_err(|error| {
            let detail = error.to_string();
            crate::diagnostics::log_warn!("{}", i18n::format(Locale::default(), "shell.startupStepFailed", &[("step", step), ("detail", &detail)]));
        })
        .ok()
}

fn restore_persisted_state(app: &App) {
    let Some(team) = tolerate("team", app.state::<agents::AgentRegistry>().team()) else {
        return;
    };
    let db_state = app.state::<DbState>();
    let Some(db) = db_state.db() else {
        return;
    };
    if let Ok(projects) = db.list_projects() {
        let legacy_roles = app
            .state::<roles::RoleRegistry>()
            .list()
            .unwrap_or_default();
        let legacy_agents = team.profiles().to_vec();
        for project in projects {
            let _ = db.seed_project_roles_if_empty(project.id, &legacy_roles);
            let _ = db.seed_project_agents_if_empty(project.id, &legacy_agents);
        }
    }
    tolerate("fill_missing_leaders", orchestration::seed::fill_missing_leaders(db, &team));
    if let (Ok(threshold), Some(state)) = (db.usage_pause_threshold(), app.try_state::<crate::state::AppState>()) {
        state.usage.set_pause_threshold(threshold);
    }
    restore_awake_from_settings(db, app.handle());
    crate::orchestrator::economy::load_state(app.handle());
    tolerate("decision_store::restore", crate::orchestrator::decision_store::restore(app.handle()));
}

fn restore_awake_from_settings(db: &crate::db::Db, app: &tauri::AppHandle) {
    let mode = crate::awake::AwakeConfig::load(db).mode;
    // O modo "tasks" depende de haver tarefas, o que só o frontend sabe.
    let should_activate = matches!(mode.as_str(), "full" | "timed");
    if should_activate {
        if let Some(state) = app.try_state::<crate::state::AppState>() {
            let _ = state.awake.set_active(true);
        }
    }
}

fn register_asset_protocol_scopes(
    app: &tauri::AppHandle,
    db: &crate::db::Db,
    data_dir: &std::path::Path,
) {
    let scope = app.asset_protocol_scope();
    let _ = scope.allow_directory(data_dir.join("attachments"), true);
    let _ = scope.allow_directory(data_dir.join("temp"), true);
    let _ = scope.allow_directory(data_dir.join("artifacts"), true);
    let Ok(projects) = db.list_projects() else {
        return;
    };
    for project in projects {
        let project_path = project.path.trim();
        if !project_path.is_empty() {
            let _ = scope.allow_directory(project_path, true);
        }
        if let Ok(artifacts) = db.list_artifact_summaries(project.id) {
            for artifact in artifacts {
                if let Some(file_path) = artifact.file_path {
                    let path = std::path::PathBuf::from(file_path.trim());
                    if path.is_absolute() {
                        let _ = scope.allow_file(&path);
                    }
                }
            }
        }
    }
}

fn spawn_ephemeral_cleanup(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async move {
        let interval = std::time::Duration::from_secs(30 * 60);
        loop {
            diagnostics::guard_step("ephemeral_cleanup", || remove_expired_rooms(&app));
            tokio::time::sleep(interval).await;
        }
    });
}

fn remove_expired_rooms(app: &tauri::AppHandle) {
    let (Some(db_state), Ok(data_dir)) = (app.try_state::<DbState>(), app.path().app_data_dir()) else {
        return;
    };
    let Some(db) = db_state.db() else { return };
    let now_ms = chrono::Utc::now().timestamp_millis();
    for room_id in db.cleanup_expired_ephemeral_rooms(now_ms).unwrap_or_default() {
        let _ = std::fs::remove_dir_all(data_dir.join("ephemeral").join(room_id));
    }
}
