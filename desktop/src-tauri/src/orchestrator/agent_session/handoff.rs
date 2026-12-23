use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{
    load_recent_work_steps_safe, work_steps_session_key, Db, DbState, GENERAL_CHANNEL_ID,
};
use crate::events::{Speaker, VokiaEvent};

use super::super::fallback::OverrideReason;
use super::super::prompts::StepPrompts;
use super::super::turns::Exchange;
use super::super::work_steps::{build_handoff_packet_with, HandoffBudgets, HandoffInput, HandoffMessage};

pub(super) const HANDOFF_WORK_STEPS_LIMIT: usize = 20;
// As últimas mensagens seguem inteiras (até o teto por mensagem); as anteriores viram a árvore de resumos.
const RECENT_MESSAGE_COUNT: usize = 8;
const RECENT_MESSAGE_CHARS: usize = 1_500;
const FALLBACK_CONVERSATION_LINES: usize = 20;

pub(super) fn detect_previous_provider(
    failed_from: Option<&(String, String)>,
    live_provider: Option<&(String, String)>,
    stored_session: Option<&str>,
    current: &(String, String),
) -> Option<(String, String)> {
    if let Some(prev) = failed_from {
        if prev != current {
            return Some(prev.clone());
        }
    }
    if let Some(prev) = live_provider {
        if prev != current {
            return Some(prev.clone());
        }
    }
    if let Some(stored) = stored_session.map(str::trim).filter(|s| !s.is_empty()) {
        if let Some((cli, rest)) = stored.split_once(':') {
            if let Some((model, _)) = rest.split_once(':') {
                if !cli.is_empty() && (cli != current.0 || (!model.is_empty() && model != current.1)) {
                    return Some((cli.to_string(), model.to_string()));
                }
            }
        } else if current.0 != "claude" {
            return Some(("claude".to_string(), String::new()));
        }
    }
    None
}

pub(super) fn handoff_reason_label(
    locale: crate::i18n::Locale,
    fallback_reason: Option<OverrideReason>,
    provider_switched: bool,
    rotating_session: bool,
) -> String {
    let reason = match fallback_reason {
        Some(OverrideReason::UsageLimit) => "usageLimit",
        Some(OverrideReason::ModelUnavailable) => "modelUnavailable",
        Some(OverrideReason::ManualTemp) => "manualSwitch",
        None if provider_switched => "providerSwitch",
        None if rotating_session => "sessionRotation",
        None => "continuity",
    };
    crate::i18n::text(locale, &format!("orchestrator.handoff.reasons.{reason}")).to_string()
}

pub(super) fn format_provider_label(provider: &(String, String)) -> String {
    if provider.1.trim().is_empty() {
        provider.0.clone()
    } else {
        format!("{} ({})", provider.0, provider.1)
    }
}

pub(super) fn build_handoff_prompts(
    exchange: &Exchange<'_>,
    agent: &Agent,
    prompts: &StepPrompts,
    previous_provider: Option<&(String, String)>,
    current_provider: &(String, String),
    reason: Option<&str>,
    context_window: Option<u64>,
) -> StepPrompts {
    let db_state = exchange.app.state::<DbState>();
    let db = db_state.db();
    let project_id = exchange.key.project_id;
    let session_key = work_steps_session_key(project_id, agent.as_str(), exchange.item_id);

    let work_steps_blocks: Vec<String> = load_recent_work_steps_safe(
        db,
        project_id,
        agent.as_str(),
        &session_key,
        HANDOFF_WORK_STEPS_LIMIT,
    )
    .into_iter()
    .map(|record| record.block)
    .collect();

    let mut all_messages = load_handoff_messages(
        db,
        project_id,
        agent,
        exchange.item_id,
        exchange.channel_id,
    );
    if all_messages.is_empty() {
        if let Ok(lines) = super::super::turns::with_cache(exchange.state, project_id, |cache| {
            Ok(cache.recent_conversation(FALLBACK_CONVERSATION_LINES))
        }) {
            all_messages = lines
                .into_iter()
                .map(|line| HandoffMessage {
                    author: String::new(),
                    text: compact_context_text(&line, RECENT_MESSAGE_CHARS),
                })
                .collect();
        }
    }
    let split_at = all_messages.len().saturating_sub(RECENT_MESSAGE_COUNT);
    let older_messages = all_messages[..split_at].to_vec();
    let recent_messages = all_messages[split_at..].to_vec();

    let open_plan_steps = load_open_plan_steps(db, project_id, exchange.item_id);
    let card_summary = exchange.card_context();

    let economic = matches!(
        exchange.state.economy.level(),
        crate::orchestrator::economy::EconomyLevel::Economic
    );
    let packet = build_handoff_packet_with(&HandoffInput {
        locale: crate::i18n::locale_from_app(exchange.app),
        from_provider: previous_provider.map(format_provider_label),
        to_provider: Some(format_provider_label(current_provider)),
        reason: reason.map(str::to_string),
        objective: (!exchange.definition.objetivo.trim().is_empty())
            .then(|| exchange.definition.objetivo.clone()),
        current_request: (!exchange.request.trim().is_empty())
            .then(|| exchange.request.to_string()),
        card_summary,
        open_plan_steps,
        recent_messages,
        older_messages,
        work_steps_blocks,
        history_pointers: Vec::new(),
    }, HandoffBudgets::for_window_with_economy(context_window, economic));

    let memory_context = db
        .map(|d| {
            let now_ms = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |dur| dur.as_millis() as i64);
            let _ = d.record_orchestration_event(
                project_id,
                "handoff_built",
                Some(agent.as_str()),
                exchange.item_id,
                &format!(r#"{{"chars":{}}}"#, packet.total_chars),
                now_ms,
            );
            let query = (!exchange.request.trim().is_empty())
                .then_some(exchange.request)
                .or_else(|| {
                    (!exchange.definition.objetivo.trim().is_empty())
                        .then_some(exchange.definition.objetivo.as_str())
                });
            crate::commands::learning::build_compact_memory_context_for_query(
                d,
                project_id,
                exchange.item_id,
                Some(agent.as_str()),
                query,
                exchange.state.economy.memory_context_chars(),
            )
        })
        .unwrap_or_default();
    let prefix = if memory_context.is_empty() {
        packet.text
    } else {
        format!("{memory_context}\n\n{}", packet.text)
    };

    // O pacote de handoff já contém objetivo, pedido, card e conversa recente: usar `follow_up` evita duplicar
    // esses blocos (2k–6k+ tokens desperdiçados) na abertura da sessão rotacionada ou trocada.
    let combined = format!("{prefix}\n\n{}", prompts.follow_up);
    StepPrompts {
        opening: combined.clone(),
        follow_up: prompts.follow_up.clone(),
        minimal: combined,
    }
}

// Abertura normal de sessão (sem troca de provedor nem rotação): injeta o resumo relevante da memória
// do projeto para que o agente não dependa apenas de chamar `memory_graph_query` por iniciativa própria.
pub(super) fn build_opening_memory_prompts(
    exchange: &Exchange<'_>,
    agent: &Agent,
    prompts: &StepPrompts,
) -> Option<StepPrompts> {
    let db_state = exchange.app.state::<DbState>();
    let db = db_state.db()?;
    let query = (!exchange.request.trim().is_empty())
        .then_some(exchange.request)
        .or_else(|| {
            (!exchange.definition.objetivo.trim().is_empty())
                .then_some(exchange.definition.objetivo.as_str())
        });
    let memory_context = crate::commands::learning::build_compact_memory_context_for_query(
        db,
        exchange.key.project_id,
        exchange.item_id,
        Some(agent.as_str()),
        query,
        exchange.state.economy.memory_context_chars(),
    );
    if memory_context.is_empty() {
        return None;
    }
    Some(StepPrompts {
        opening: format!("{memory_context}\n\n{}", prompts.opening),
        follow_up: prompts.follow_up.clone(),
        minimal: format!("{memory_context}\n\n{}", prompts.minimal),
    })
}

pub(super) fn compact_context_text(raw: &str, max_chars: usize) -> String {
    let raw = crate::task::summarize_terminal_output(raw);
    let raw = raw.as_str();
    // Tool-result clearing: remove blocos verbosos de stdout/compilação antes de compactar.
    let mut cleaned_lines: Vec<&str> = Vec::new();
    let mut skipping_verbose = false;
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("Compiling ")
            || trimmed.starts_with("Finished `")
            || trimmed.starts_with("Running unittests ")
            || trimmed.starts_with("at ")
        {
            if !skipping_verbose {
                cleaned_lines.push("[saída de build/teste compactada]");
                skipping_verbose = true;
            }
            continue;
        }
        skipping_verbose = false;
        cleaned_lines.push(trimmed);
    }
    let normalized: String = cleaned_lines
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if normalized.chars().count() <= max_chars {
        normalized
    } else {
        let truncated: String = normalized.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{truncated}…")
    }
}

pub(super) fn same_task_family(msg_item: Option<&str>, target_item: &str) -> bool {
    let Some(msg_item) = msg_item else {
        return false;
    };
    if msg_item == target_item {
        return true;
    }
    if let Some((parent, _)) = target_item.split_once('.') {
        if msg_item == parent || msg_item.starts_with(&format!("{parent}.")) {
            return true;
        }
    }
    msg_item.starts_with(&format!("{target_item}."))
}

pub(super) fn load_handoff_messages(
    db: Option<&Db>,
    project_id: i64,
    agent: &Agent,
    item_id: Option<&str>,
    channel_id: Option<i64>,
) -> Vec<HandoffMessage> {
    let Some(db) = db else {
        return Vec::new();
    };
    let Ok(events) = db.load_history(project_id) else {
        return Vec::new();
    };
    let agent_speaker = Speaker::from(agent.clone());
    let collected: Vec<HandoffMessage> = events
        .into_iter()
        .filter_map(|event| match event {
            VokiaEvent::Message {
                from,
                to,
                text,
                channel_id: msg_channel,
                item_id: msg_item,
                is_error,
                ..
            } => {
                if is_error || text.trim().is_empty() {
                    return None;
                }
                let matches_scope = if let Some(target_item) = item_id {
                    same_task_family(msg_item.as_deref(), target_item)
                } else if let Some(target_channel) = channel_id {
                    msg_channel == Some(target_channel)
                        || (target_channel == GENERAL_CHANNEL_ID
                            && msg_channel.is_none()
                            && msg_item.is_none())
                } else {
                    from == agent_speaker || to == agent_speaker
                };
                if !matches_scope {
                    return None;
                }
                let compacted = compact_context_text(&text, RECENT_MESSAGE_CHARS);
                (!compacted.is_empty()).then(|| HandoffMessage {
                    author: from.as_str().to_string(),
                    text: compacted,
                })
            }
            _ => None,
        })
        .collect();
    collected
}

pub(super) fn load_open_plan_steps(db: Option<&Db>, project_id: i64, item_id: Option<&str>) -> Vec<String> {
    let (Some(db), Some(item_id)) = (db, item_id) else {
        return Vec::new();
    };
    let mut steps = Vec::new();
    if let Ok(criteria) = db.plan_criteria(project_id, item_id) {
        for criterion in criteria.into_iter().filter(|c| !c.done) {
            steps.push(format!("[ ] {}: {}", criterion.id, criterion.text));
        }
    }
    if steps.is_empty() {
        if let Ok(stages) = db.plan_stages(project_id, item_id) {
            for stage in stages
                .into_iter()
                .filter(|s| s.column.as_deref() != Some("Done"))
            {
                let col = stage.column.as_deref().unwrap_or("Backlog");
                steps.push(format!("{} ({col}): {}", stage.id, stage.title));
            }
        }
    }
    steps
}

pub(super) fn record_provider_switch_card_activity(
    app: &AppHandle,
    project_id: i64,
    item_id: &str,
    from: &(String, String),
    to: &(String, String),
    reason: Option<OverrideReason>,
) {
    let state = app.state::<DbState>();
    let Some(db) = state.db() else {
        return;
    };
    let reason_text = reason.map(|r| match r {
        OverrideReason::UsageLimit => " (limite de uso)",
        OverrideReason::ModelUnavailable => " (modelo indisponível)",
        OverrideReason::ManualTemp => " (troca manual)",
    });
    let text = format!(
        "Troca de provedor: {} → {}{}",
        format_provider_label(from),
        format_provider_label(to),
        reason_text.unwrap_or("")
    );
    if db.add_card_activity(project_id, item_id, &text).is_ok() {
        let _ = super::super::emit::emit_backlog_changed(app, project_id);
    }
}
