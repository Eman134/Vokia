use std::sync::atomic::AtomicU32;
use std::sync::Mutex as StdMutex;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::claude::Access;
use crate::i18n::locale_from_app;
use crate::permissions::PermissionGate;
use crate::providers::ProviderRegistry;
use crate::session_key::SessionKey;
use crate::state::AppState;

use super::adapters::ProviderAdapter;
use super::agent_session::AgentCall;
use super::console::ConsoleSink;
use super::fallback::resolve_program_for;
use super::session_pool::NO_PID;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DelegationVerdict {
    pub should_delegate: bool,
    pub wait_for_reply: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DelegationSource {
    McpTool,
    TextFallback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum HeuristicOutcome {
    Decided(DelegationVerdict),
    Ambiguous,
}

pub(crate) struct DelegationCheckInput<'a> {
    pub provider_id: &'a str,
    pub from_agent: &'a str,
    pub target_agent: &'a str,
    pub request: &'a str,
    pub visible_reply: &'a str,
    pub original_user_text: &'a str,
    pub source: DelegationSource,
    pub is_parallel_batch: bool,
}

#[derive(Deserialize)]
struct LlmGateJson {
    delegate: bool,
    #[serde(default)]
    wait: bool,
}

const PURE_GREETINGS: &[&str] = &[
    "oi", "ola", "olá", "eai", "e ai", "e aí", "bom dia", "boa tarde", "boa noite",
    "hello", "hi", "hey", "obrigado", "obrigada", "valeu", "thanks", "thank you", "ok", "blz",
];

const GREETING_WORDS: &[&str] = &["oi", "olá", "ola", "hello", "hi", "hey"];

const BROADCAST_CUES: &[&str] = &[
    "todos os agentes", "todo o time", "toda a equipe", "todos vocês", "todos voces",
    "all agents", "whole team", "everyone", "cada agente",
];

const WAIT_CONSOLIDATE_CUES: &[&str] = &[
    "aguardando", "consolidar", "consolidado", "unificar", "resumir", "sintetizar",
    "compilar", "comparar", "juntar as respostas", "depois retorno", "volto com",
    "com o resumo", "em mãos", "quando chegar", "quando receber", "quando responder",
    "quando retornar", "retornar,", "depois passo", "depois faço", "depois faco",
    "assim que receber", "assim que responder", "assim que chegar", "assim que retornar",
    "waiting for", "consolidate", "summarize", "synthesize", "compile the", "once they respond",
    "once i receive", "once i have", "when it arrives", "when they respond", "when they return",
    "as soon as i get", "once it returns",
];

const RETURN_TO_CALLER_CUES: &[&str] = &[
    "<retorno>", "me devolva", "devolva por", "devolva o", "devolva um", "devolva uma",
    "me retorne", "retorne com", "report back", "return to me", "send back",
];

const DIRECT_ACTION_CUES: &[&str] = &[
    "crie", "criar", "implemente", "implementar", "corrija", "corrigir", "verifique",
    "verificar", "analise", "analisar", "análise", "liste", "listar", "pesquise", "pesquisar",
    "revise", "revisar", "refatore", "refatorar", "teste", "testar", "rode", "rodar",
    "execute", "executar", "investigue", "investigar", "mande", "envie", "responda",
    "extraia", "extrair", "extração", "remova", "remover", "remoção", "ajuste", "ajustar",
    "altere", "alterar", "edite", "editar", "atualize", "atualizar", "configure", "configurar",
    "create", "implement", "fix", "check", "analyze", "analysis", "list", "search", "review",
    "refactor", "test", "run", "execute", "investigate", "send", "reply",
    "extract", "extraction", "remove", "adjust", "edit", "update", "configure",
];

const TRIVIAL_REQUESTS: &[&str] = &[
    "ok", "obrigado", "obrigada", "valeu", "entendido", "feito", "pronto", "thanks", "done",
    "...", "-",
];

/// Camada de validação em 2 estágios:
/// 1) Heurística determinística (0 tokens) resolve os casos claros.
/// 2) Só em casos ambíguos consulta o modelo mais básico (`tiers.basic`) com prompt enxuto e `Access::TextOnly`.
pub(crate) async fn validate_delegation(
    app: &AppHandle,
    input: &DelegationCheckInput<'_>,
) -> DelegationVerdict {
    match evaluate_deterministic(input) {
        HeuristicOutcome::Decided(verdict) => verdict,
        HeuristicOutcome::Ambiguous => {
            if let Some(verdict) = evaluate_with_basic_model(app, input).await {
                return verdict;
            }
            // Fallback conservador se o modelo básico falhar/timeout.
            DelegationVerdict {
                should_delegate: matches!(input.source, DelegationSource::McpTool),
                wait_for_reply: false,
            }
        }
    }
}

fn evaluate_deterministic(input: &DelegationCheckInput<'_>) -> HeuristicOutcome {
    let req = input.request.trim();
    if input.from_agent.eq_ignore_ascii_case(input.target_agent) {
        return HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: false,
            wait_for_reply: false,
        });
    }
    if req.is_empty() || is_trivial_request(req) {
        return HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: false,
            wait_for_reply: false,
        });
    }

    let user_lower = input.original_user_text.trim().to_lowercase();
    let is_broadcast = contains_any(&user_lower, BROADCAST_CUES);
    if is_pure_greeting(&user_lower) && !is_broadcast {
        return HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: false,
            wait_for_reply: false,
        });
    }

    let wants_wait = should_wait_for_consolidation(input, &user_lower, is_broadcast);

    if is_broadcast {
        return HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: true,
            wait_for_reply: wants_wait,
        });
    }

    let req_lower = req.to_lowercase();
    let has_clear_action = req.chars().count() >= 18 || contains_any(&req_lower, DIRECT_ACTION_CUES);

    match input.source {
        DelegationSource::McpTool => {
            if has_clear_action {
                HeuristicOutcome::Decided(DelegationVerdict {
                    should_delegate: true,
                    wait_for_reply: wants_wait,
                })
            } else {
                HeuristicOutcome::Ambiguous
            }
        }
        DelegationSource::TextFallback => {
            // Texto livre com ação concreta e pedido substancial passa sem gastar tokens; casos curtos/vagos vão ao modelo básico.
            if req.chars().count() >= 24 && contains_any(&req_lower, DIRECT_ACTION_CUES) {
                HeuristicOutcome::Decided(DelegationVerdict {
                    should_delegate: true,
                    wait_for_reply: wants_wait,
                })
            } else {
                HeuristicOutcome::Ambiguous
            }
        }
    }
}

fn should_wait_for_consolidation(
    input: &DelegationCheckInput<'_>,
    user_lower: &str,
    is_broadcast: bool,
) -> bool {
    if is_broadcast && asks_for_greeting(user_lower) {
        return false;
    }
    let reply_lower = input.visible_reply.to_lowercase();
    if contains_any(&reply_lower, WAIT_CONSOLIDATE_CUES) {
        return true;
    }
    let req_lower = input.request.to_lowercase();
    if contains_any(&req_lower, RETURN_TO_CALLER_CUES) {
        return true;
    }
    if input.is_parallel_batch && contains_any(user_lower, WAIT_CONSOLIDATE_CUES) {
        return true;
    }
    false
}

// Palavra inteira: "depois" contém "oi" e "arquivo hipotético" contém "hi".
fn asks_for_greeting(lower: &str) -> bool {
    lower
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| GREETING_WORDS.contains(&word))
}

fn is_pure_greeting(lower: &str) -> bool {
    let cleaned = lower
        .trim_matches(|c: char| !c.is_alphanumeric() && c != ' ')
        .trim();
    if cleaned.is_empty() {
        return true;
    }
    PURE_GREETINGS.iter().any(|g| cleaned == *g)
}

fn is_trivial_request(req: &str) -> bool {
    let cleaned = req
        .trim()
        .to_lowercase()
        .trim_matches(|c: char| !c.is_alphanumeric() && c != ' ')
        .trim()
        .to_string();
    cleaned.len() < 3 || TRIVIAL_REQUESTS.iter().any(|t| cleaned == *t)
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|needle| haystack.contains(needle))
}

async fn evaluate_with_basic_model(
    app: &AppHandle,
    input: &DelegationCheckInput<'_>,
) -> Option<DelegationVerdict> {
    let locale = locale_from_app(app);
    let providers = app.try_state::<ProviderRegistry>()?;
    let app_state = app.try_state::<AppState>()?;
    let adapter = ProviderAdapter::from_cli(locale, input.provider_id, &providers).ok()?;
    let provider = adapter.config().clone();
    let basic_model = if !provider.tiers.basic.trim().is_empty() {
        provider.tiers.basic.clone()
    } else {
        provider.default_model.clone()
    };
    let agent = Agent::from_stored(input.from_agent).unwrap_or_else(Agent::ember);
    let (program, user_args) =
        resolve_program_for(locale, &agent, &provider.default_command).ok()?;

    let prompt = format!(
        "Classify this agent delegation. Reply ONLY with compact JSON {{\"delegate\":bool,\"wait\":bool}}.\n\
         User: {}\n\
         From: {} -> To: {}\n\
         Delegation: {}\n\
         Reply: {}\n\
         Rules: delegate=true only if target must execute real work; wait=true only if {} must consolidate target's output before finishing.",
        clip(input.original_user_text, 180),
        input.from_agent,
        input.target_agent,
        clip(input.request, 200),
        clip(input.visible_reply, 160),
        input.from_agent
    );

    let call = AgentCall::for_text_ask(
        adapter,
        program,
        user_args,
        "Output ONLY valid JSON: {\"delegate\":true|false,\"wait\":true|false}. No prose.".to_string(),
        basic_model,
    );

    let granted = StdMutex::new(std::collections::HashSet::new());
    let gate = PermissionGate {
        app,
        broker: &app_state.permissions,
        agent: agent.clone(),
        project_id: 0,
        item_id: None,
        room_id: None,
        granted: &granted,
        grant_per_session: false,
    };
    let pid = AtomicU32::new(NO_PID);
    let key = SessionKey {
        project_id: 0,
        agent,
    };
    let console = ConsoleSink::new(app, key, None);

    let reply = tokio::time::timeout(
        std::time::Duration::from_secs(12),
        call.adapter.run_fresh(
            Access::TextOnly,
            gate,
            &pid,
            &call,
            &prompt,
            &console,
            app_state.sessions.adapters(),
        ),
    )
    .await
    .ok()?
    .ok()?;

    parse_gate_json(&reply.text)
}

fn parse_gate_json(raw: &str) -> Option<DelegationVerdict> {
    let start = raw.find('{')?;
    let end = raw.rfind('}')?;
    if end < start {
        return None;
    }
    let parsed: LlmGateJson = serde_json::from_str(&raw[start..=end]).ok()?;
    Some(DelegationVerdict {
        should_delegate: parsed.delegate,
        wait_for_reply: parsed.delegate && parsed.wait,
    })
}

fn clip(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    let mut out: String = trimmed.chars().take(max_chars).collect();
    out.push('…');
    out
}

#[cfg(test)]
#[path = "../../tests/ephemeral_delegation_gate_tests.rs"]
mod tests;
