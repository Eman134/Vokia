mod antigravity;
mod claude;
mod codex;
mod gemini_cli;
mod opencode;

use crate::agents::CliPreset;

use super::config::ProviderConfig;
use super::model::{ModelTiers, ProviderAuthDiagnosticRules};

pub(super) fn empty_tiers() -> ModelTiers {
    ModelTiers {
        basic: String::new(),
        intermediate: String::new(),
        advanced: String::new(),
    }
}

pub(crate) fn initial_presets() -> Vec<CliPreset> {
    initial_providers()
        .into_iter()
        .map(ProviderConfig::into_preset)
        .collect()
}

pub(super) fn default_rate_limit_patterns() -> Vec<String> {
    vec_str(&[
        "usage_limit_reached",
        "hit your limit",
        "out of extra usage",
        "rate_limit_error",
        "limite esgotado",
        "429",
        "quota",
        "resource_exhausted",
        "rate limit",
        "too many requests",
    ])
}

fn default_model_unavailable_patterns() -> Vec<String> {
    vec_str(&[
        "model_not_found",
        "does not have access to",
        "not available for your account",
        "model is not supported",
    ])
}

pub(crate) fn initial_providers() -> Vec<ProviderConfig> {
    vec![
        claude::claude(),
        codex::codex(),
        opencode::opencode(),
        antigravity::antigravity(),
        gemini_cli::gemini_cli(),
    ]
}

pub(super) fn default_auth_diagnostics() -> ProviderAuthDiagnosticRules {
    ProviderAuthDiagnosticRules {
        version_args: vec_str(&["--version"]),
        unauthorized_401_patterns: vec_str(&[
            "401",
            "unauthorized",
            "invalid api key",
            "invalid_api_key",
            "authentication_error",
            "invalid token",
            "chave inválida",
        ]),
        forbidden_403_patterns: vec_str(&[
            "403",
            "forbidden",
            "permission_error",
            "plan inactive",
            "plano inativo",
            "subscription",
            "billing",
            "vpn",
            "access denied",
        ]),
        incompatible_patterns: vec_str(&[
            "settings.json",
            "database",
            "migration",
            "schema version",
            "newer version",
            "incompatible",
            "unsupported version",
        ]),
        unauthorized_401_hint: Some(
            "Credencial recusada (401). Verifique se a chave ou sessão ainda é válida.".to_string(),
        ),
        forbidden_403_hint: Some(
            "Requisição recusada (403): verifique plano ativo, permissões da conta ou rede/VPN."
                .to_string(),
        ),
    }
}

pub(super) fn vec_str(items: &[&str]) -> Vec<String> {
    items.iter().map(|item| (*item).to_string()).collect()
}
