use std::path::Path;

use crate::claude::{classify_provider_error, ClaudeError};
use crate::providers::ProviderConfig;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RpcError {
    pub code: i64,
    pub message: String,
}

impl std::fmt::Display for RpcError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.code != 0 {
            write!(f, "{} (código RPC {})", self.message, self.code)
        } else {
            f.write_str(&self.message)
        }
    }
}

impl std::error::Error for RpcError {}

// ==========================================
// 2. Resiliência e diagnósticos em PT-BR
// ==========================================

pub fn is_code_mode_model(model: &str) -> bool {
    let lower = model.trim().to_ascii_lowercase();
    lower.contains("gpt-6") || lower.contains("gpt6") || lower.contains("code-mode")
}

/// Verifica se uma instalação nativa do Codex possui o binário auxiliar `codex-code-mode-host`
/// quando o modelo selecionado exige code-mode (ex.: família GPT-6).
pub fn detect_missing_code_mode_host(
    program_dir: &Path,
    path_has_host: bool,
    model: &str,
) -> Option<String> {
    if !is_code_mode_model(model) || path_has_host {
        return None;
    }
    let host_bin = if cfg!(windows) {
        "codex-code-mode-host.exe"
    } else {
        "codex-code-mode-host"
    };
    let sibling = program_dir.join(host_bin);
    if sibling.is_file() {
        return None;
    }
    Some(missing_code_mode_host_message(model))
}

pub(super) fn enrich_code_mode_error(err: ClaudeError, program: &Path, model: &str) -> ClaudeError {
    if !is_code_mode_model(model) {
        return err;
    }
    let lower = err.to_string().to_ascii_lowercase();
    let looks_like_host_failure = lower.contains("code-mode")
        || lower.contains("code_mode")
        || lower.contains("enoent")
        || lower.contains("not found");
    if !looks_like_host_failure {
        return err;
    }
    let path_has_host = which::which("codex-code-mode-host").is_ok();
    if let Some(dir) = program.parent() {
        if let Some(msg) = detect_missing_code_mode_host(dir, path_has_host, model) {
            return ClaudeError::Reported(msg);
        }
    }
    err
}

pub(super) fn missing_code_mode_host_message(model: &str) -> String {
    let target = if model.trim().is_empty() {
        "o modelo selecionado"
    } else {
        model.trim()
    };
    format!(
        "Instalação incompleta do Codex CLI: o binário auxiliar 'codex-code-mode-host' exigido por {target} não foi encontrado. Reinstale ou atualize o Codex CLI completo (ou escolha outro modelo / altere o protocolo do provedor para 'codex-jsonl')."
    )
}

pub(super) fn incompatible_binary_message(detail: &str) -> String {
    let suffix = detail.trim();
    if suffix.is_empty() {
        "A versão instalada do Codex CLI é antiga ou incompatível com 'codex app-server'. Atualize o Codex CLI (ex.: npm i -g @openai/codex) ou altere o protocolo do provedor 'codex' para 'codex-jsonl' nas configurações de provedores.".to_string()
    } else {
        format!(
            "A versão instalada do Codex CLI é antiga ou incompatível com 'codex app-server' ({suffix}). Atualize o Codex CLI (ex.: npm i -g @openai/codex) ou altere o protocolo do provedor 'codex' para 'codex-jsonl' nas configurações de provedores."
        )
    }
}

pub(super) fn state_db_backfill_message(detail: &str) -> String {
    format!(
        "O Codex excedeu o tempo limite ao sincronizar o banco local de estado ({detail}). Aguarde a migração inicial terminar e tente novamente; se persistir, execute 'codex' uma vez no terminal para concluir o backfill ou altere temporariamente o protocolo do provedor para 'codex-jsonl'."
    )
}

pub fn classify_app_server_error(
    message: &str,
    model: &str,
    provider: Option<&ProviderConfig>,
) -> ClaudeError {
    let lower = message.to_ascii_lowercase();

    if let Some(provider) = provider {
        if let Some(classified) = classify_provider_error(
            &provider.id,
            model,
            message,
            &provider.rate_limit_patterns,
            &provider.model_unavailable_patterns,
        ) {
            return classified;
        }
    }

    if lower.contains("state db backfill")
        || (lower.contains("timed out") && lower.contains("backfill"))
    {
        return ClaudeError::Reported(state_db_backfill_message(message.trim()));
    }

    if lower.contains("codex-code-mode-host")
        || lower.contains("code-mode-host")
        || lower.contains("code_mode_host")
        || (lower.contains("code mode") && lower.contains("host"))
    {
        return ClaudeError::Reported(missing_code_mode_host_message(model));
    }

    if lower.contains("unrecognized subcommand")
        || lower.contains("unknown subcommand")
        || (lower.contains("unexpected argument") && lower.contains("app-server"))
        || lower.contains("method not found")
        || lower.contains("-32601")
    {
        return ClaudeError::Reported(incompatible_binary_message(message));
    }

    ClaudeError::Reported(message.to_string())
}

pub(super) fn is_thread_not_found_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("thread not found")
        || lower.contains("unknown thread")
        || lower.contains("invalid thread")
        || lower.contains("no such thread")
        || lower.contains("session not found")
}

pub(super) fn is_no_active_turn_error(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    lower.contains("no active turn")
        || lower.contains("turn not active")
        || lower.contains("turn already completed")
        || lower.contains("not running")
        || lower.contains("expectedturnid")
        || lower.contains("expected_turn_id")
}
