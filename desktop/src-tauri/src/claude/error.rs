use std::fmt;
use std::time::Duration;

use chrono::Local;

use crate::i18n::{self, Locale};

use super::reset_time::usage_limit_from_message;
use super::stream::UsageLimit;

// Saída técnica maior que isso (stack trace, JSON de stream) não ajuda quem lê; o final costuma trazer a causa.
const DETAILS_MAX_CHARS: usize = 4000;
const DETAILS_TRUNCATED_MARK: char = '…';

#[derive(Debug)]
pub enum ClaudeError {
    Spawn(std::io::Error),
    Exit { code: Option<i32>, message: String },
    InvalidJson(serde_json::Error),
    MissingResult,
    Reported(String),
    UsageLimit(UsageLimit),
    LimitExhausted,
    ModelUnavailable {
        provider: String,
        model: String,
        detail: String,
    },
    ProviderAuthOrBilling {
        provider: String,
        reason: String,
    },
    BypassUnsupported {
        provider: String,
    },
    Timeout(Duration),
    // Um turno isolado usou uma ferramenta que deveria estar desligada.
    UnexpectedTool(String),
    SessionClosed(String),
    Mcp(String),
    ForCli {
        cli: String,
        inner: Box<ClaudeError>,
    },
}

impl ClaudeError {
    pub fn with_cli(self, cli: impl Into<String>) -> Self {
        let cli = cli.into();
        match self {
            ClaudeError::ForCli { inner, .. } => ClaudeError::ForCli { cli, inner },
            other => ClaudeError::ForCli {
                cli,
                inner: Box::new(other),
            },
        }
    }

    pub fn is_session_loss(&self) -> bool {
        match self {
            ClaudeError::ForCli { inner, .. } => inner.is_session_loss(),
            ClaudeError::Timeout(_) => true,
            // Limite e login não se resolvem reabrindo a sessão: seguem para o fluxo próprio.
            ClaudeError::SessionClosed(reason) => {
                !is_limit_message(reason) && classify_auth_or_billing_message(reason).is_none()
            }
            _ => false,
        }
    }

    pub fn usage_limit(&self) -> Option<UsageLimit> {
        match self {
            ClaudeError::ForCli { inner, .. } => inner.usage_limit(),
            ClaudeError::UsageLimit(limit) => Some(*limit),
            ClaudeError::Reported(message)
            | ClaudeError::Exit { message, .. }
            | ClaudeError::SessionClosed(message) if is_limit_message(message) => {
                usage_limit_from_message(message, Local::now())
            }
            _ => None,
        }
    }

    pub fn is_limit(&self) -> bool {
        match self {
            ClaudeError::ForCli { inner, .. } => inner.is_limit(),
            ClaudeError::UsageLimit(_) | ClaudeError::LimitExhausted => true,
            ClaudeError::Reported(message)
            | ClaudeError::Exit { message, .. }
            | ClaudeError::SessionClosed(message) => is_limit_message(message),
            _ => false,
        }
    }

    pub fn is_model_unavailable(&self) -> bool {
        match self {
            ClaudeError::ForCli { inner, .. } => inner.is_model_unavailable(),
            ClaudeError::ModelUnavailable { .. } => true,
            _ => false,
        }
    }

    pub fn auth_or_billing_reason(&self) -> Option<(Option<&str>, String)> {
        match self {
            ClaudeError::ForCli { cli, inner } => inner
                .auth_or_billing_reason()
                .map(|(p, r)| (Some(p.unwrap_or(cli.as_str())), r)),
            ClaudeError::ProviderAuthOrBilling { provider, reason } => {
                Some((Some(provider.as_str()), reason.clone()))
            }
            ClaudeError::Reported(message)
            | ClaudeError::Exit { message, .. }
            | ClaudeError::SessionClosed(message) => {
                classify_auth_or_billing_message(message).map(|reason| (None, reason))
            }
            _ => None,
        }
    }

    pub fn is_auth_or_billing(&self) -> bool {
        self.auth_or_billing_reason().is_some()
    }
}

pub fn classify_auth_or_billing_message(text: &str) -> Option<String> {
    let lower = text.to_ascii_lowercase();
    if lower.contains("payment is past due")
        || lower.contains("past due")
        || lower.contains("credit balance is too low")
        || lower.contains("insufficient_quota")
        || lower.contains("billing")
        || lower.contains("can't use your") && lower.contains("subscription")
        || lower.contains("subscription") && (lower.contains("expired") || lower.contains("inactive"))
    {
        return Some("Assinatura vencida ou pagamento pendente.".to_string());
    }
    if lower.contains("account suspended") || lower.contains("account disabled") {
        return Some("Conta suspensa ou desativada no provedor.".to_string());
    }
    if lower.contains("invalid api key")
        || lower.contains("invalid_api_key")
        || lower.contains("authentication failed")
        || lower.contains("not logged in")
        || lower.contains("please login")
        || lower.contains("please log in")
        || lower.contains("unauthenticated")
        || lower.contains("unauthorized")
    {
        return Some("Autenticação necessária ou credencial inválida.".to_string());
    }
    None
}

pub fn classify_provider_error(
    provider: &str,
    model: &str,
    message: &str,
    limit_patterns: &[String],
    unavailable_patterns: &[String],
) -> Option<ClaudeError> {
    let lower = message.to_ascii_lowercase();
    if let Some(reason) = classify_auth_or_billing_message(message) {
        return Some(ClaudeError::ProviderAuthOrBilling {
            provider: provider.to_string(),
            reason,
        });
    }
    if unavailable_patterns
        .iter()
        .any(|pattern| !pattern.is_empty() && lower.contains(&pattern.to_ascii_lowercase()))
    {
        return Some(ClaudeError::ModelUnavailable {
            provider: provider.to_string(),
            model: model.to_string(),
            detail: message.to_string(),
        });
    }
    if is_limit_message(message)
        || limit_patterns
            .iter()
            .any(|pattern| !pattern.is_empty() && lower.contains(&pattern.to_ascii_lowercase()))
    {
        return Some(ClaudeError::LimitExhausted);
    }
    None
}

// Resposta curta e sem ação que só repete o aviso de cota: o provedor entregou o erro como texto do agente.
const LIMIT_NOTICE_MAX_CHARS: usize = 400;

pub fn is_limit_notice_reply(text: &str, limit_patterns: &[String]) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().count() > LIMIT_NOTICE_MAX_CHARS {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    is_limit_message(trimmed)
        || limit_patterns
            .iter()
            .any(|pattern| !pattern.is_empty() && lower.contains(&pattern.to_ascii_lowercase()))
}

fn is_limit_message(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("quota reached")
        || lower.contains("usage_limit_reached")
        || lower.contains("hit your limit")
        || lower.contains("out of extra usage")
        || lower.contains("rate_limit_error")
        || lower.contains("limite esgotado")
}

impl ClaudeError {
    // Texto para o usuário: o resumo na primeira linha e, quando a CLI deixou saída técnica, ela vem depois,
    // para a tela mostrar recolhida. O `Display` continua sendo o texto completo, usado em logs e no registro.
    pub fn user_message_in(&self, locale: Locale) -> String {
        self.user_message_for("claude", locale)
    }

    pub fn display(&self, locale: Locale) -> String {
        self.display_with_cli("claude", locale)
    }

    fn user_message_for(&self, cli: &str, locale: Locale) -> String {
        match self {
            ClaudeError::ForCli { cli, inner } => inner.user_message_for(cli, locale),
            _ if self.is_limit() => i18n::text(locale, "claudeError.limitSummary").to_string(),
            ClaudeError::SessionClosed(reason) => with_details(
                i18n::format(locale, "claudeError.sessionClosedSummary", &[("cli", cli)]),
                reason,
            ),
            ClaudeError::Exit {
                code: Some(code),
                message,
            } => with_details(
                i18n::format(
                    locale,
                    "claudeError.exitWithCodeSummary",
                    &[("cli", cli), ("code", &code.to_string())],
                ),
                message,
            ),
            ClaudeError::Exit { code: None, message } => with_details(
                i18n::format(locale, "claudeError.exitInterruptedSummary", &[("cli", cli)]),
                message,
            ),
            other => other.display_with_cli(cli, locale),
        }
    }

    fn display_with_cli(&self, cli: &str, locale: Locale) -> String {
        match self {
            ClaudeError::ForCli { cli, inner } => inner.display_with_cli(cli, locale),
            ClaudeError::Spawn(error) => i18n::format(
                locale,
                "claudeError.spawn",
                &[("cli", cli), ("error", &error.to_string())],
            ),
            ClaudeError::Exit { message, .. } if is_limit_message(message) => {
                i18n::text(locale, "claudeError.limitSummary").to_string()
            }
            ClaudeError::Exit {
                code: Some(code),
                message,
            } => i18n::format(
                locale,
                "claudeError.exitWithCode",
                &[("cli", cli), ("code", &code.to_string()), ("message", message)],
            ),
            ClaudeError::Exit {
                code: None,
                message,
            } => i18n::format(
                locale,
                "claudeError.exitInterrupted",
                &[("cli", cli), ("message", message)],
            ),
            ClaudeError::InvalidJson(error) => i18n::format(
                locale,
                "claudeError.invalidJson",
                &[("cli", cli), ("error", &error.to_string())],
            ),
            ClaudeError::MissingResult => {
                i18n::format(locale, "claudeError.missingResult", &[("cli", cli)])
            }
            ClaudeError::UnexpectedTool(tool) => {
                i18n::format(locale, "claudeError.unexpectedTool", &[("cli", cli), ("tool", tool)])
            }
            ClaudeError::Timeout(limit) => i18n::format(
                locale,
                "claudeError.timeout",
                &[("cli", cli), ("seconds", &limit.as_secs().to_string())],
            ),
            ClaudeError::Reported(message) if is_limit_message(message) => {
                i18n::text(locale, "claudeError.limitSummary").to_string()
            }
            ClaudeError::Reported(message) => i18n::format(
                locale,
                "claudeError.reported",
                &[("cli", cli), ("message", message)],
            ),
            ClaudeError::UsageLimit(_) | ClaudeError::LimitExhausted => {
                i18n::text(locale, "claudeError.limitSummary").to_string()
            }
            ClaudeError::ModelUnavailable {
                provider,
                model,
                detail,
            } => i18n::format(
                locale,
                "claudeError.modelUnavailable",
                &[("model", model), ("provider", provider), ("detail", detail)],
            ),
            ClaudeError::ProviderAuthOrBilling { provider, reason } => i18n::format(
                locale,
                "claudeError.providerAuthOrBilling",
                &[("provider", provider), ("reason", reason)],
            ),
            ClaudeError::BypassUnsupported { provider } => {
                i18n::format(locale, "claudeError.bypassUnsupported", &[("provider", provider)])
            }
            ClaudeError::SessionClosed(reason) => i18n::format(
                locale,
                "claudeError.sessionClosed",
                &[("cli", cli), ("reason", reason)],
            ),
            ClaudeError::Mcp(reason) => {
                i18n::format(locale, "claudeError.mcp", &[("reason", reason)])
            }
        }
    }
}

fn with_details(summary: String, raw: &str) -> String {
    let raw = raw.trim();
    if raw.is_empty() {
        return summary;
    }
    let total = raw.chars().count();
    if total <= DETAILS_MAX_CHARS {
        return format!("{summary}\n{raw}");
    }
    let tail: String = raw.chars().skip(total - (DETAILS_MAX_CHARS - 1)).collect();
    format!("{summary}\n{DETAILS_TRUNCATED_MARK}{tail}")
}

impl fmt::Display for ClaudeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.display(Locale::PtBr))
    }
}

#[cfg(test)]
#[path = "../../tests/claude_error_tests.rs"]
mod tests;
