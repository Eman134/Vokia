use super::super::super::registry::Binding;
use super::super::super::slot::SlotDecision;
use super::super::backlog::ensure_title_length;
use super::super::refusal_or_system;
use super::super::ToolText;
use super::super::DECISION_ALREADY_REGISTERED;
use super::super::DECISION_REGISTERED;
use super::super::PLAN_ALREADY_AWAITS_USER;
use super::super::PROBLEM_ACTIVITY;
use super::super::PROBLEM_DECISION_OPENED;
use super::super::PROBLEM_DECISION_TITLE;
use super::super::PROBLEM_EMPTY;
use super::super::PROBLEM_EVENT;
use super::super::PROBLEM_NOTICE;
use super::super::PROBLEM_OPTION_CONTINUE;
use super::super::PROBLEM_OPTION_SOLVE;
use super::super::PROBLEM_RECORDED;
use super::super::PROPOSAL_ALREADY_REGISTERED;
use super::super::PROPOSAL_EMPTY_TITLE;
use super::super::PROPOSAL_REGISTERED;
use super::super::SYSTEM_FAILURE;
use super::args::{DecisionArgs, PostChannelArgs, ProposalArgs, ReportProblemArgs};
use super::delegate::check_item;
use crate::agents::AgentRegistry;
use crate::commands::channels::post_agent_message;
use crate::db::DbState;
use crate::events::DecisionKind;
use crate::events::RequestProposal;
use crate::events::VokiaEvent;
use crate::i18n::format;
use crate::i18n::locale_from_app;
use crate::i18n::text;
use crate::i18n::Locale;
use crate::task::mentioned_agents;
use tauri::AppHandle;
use tauri::Manager;

pub(in crate::mcp::tools) fn request_decision(
    app: &AppHandle,
    binding: &Binding,
    args: DecisionArgs,
) -> ToolText {
    let locale = crate::i18n::locale_from_app(app);
    let decision = SlotDecision::validated(
        &args.kind,
        &args.title,
        args.detail.as_deref().unwrap_or_default(),
        args.options.iter().flatten().map(String::as_str),
    )?
    .with_fast_path_options(locale)
    .with_questions(args.questions, locale)?
    .concise(locale)?;
    let mut slot = binding.slot.lock();
    if decision.kind == DecisionKind::Aprovacao && has_proposed_plan(app, binding.project_id, slot.item_id.as_deref()) {
        return Err(PLAN_ALREADY_AWAITS_USER.get(locale).to_string());
    }
    if slot.decision.is_some() {
        return Err(DECISION_ALREADY_REGISTERED.get(locale).to_string());
    }
    slot.decision = Some(decision);
    Ok(DECISION_REGISTERED.get(locale).to_string())
}

fn has_proposed_plan(app: &AppHandle, project_id: i64, item_id: Option<&str>) -> bool {
    let state = app.state::<DbState>();
    item_id
        .zip(state.db())
        .is_some_and(|(item, db)| db.has_proposed_plan(project_id, item).unwrap_or(false))
}

pub(in crate::mcp::tools) fn propose_request(
    locale: Locale,
    binding: &Binding,
    args: ProposalArgs,
) -> ToolText {
    let title = args.title.trim();
    if title.is_empty() {
        return Err(PROPOSAL_EMPTY_TITLE.get(locale).to_string());
    }
    ensure_title_length(locale, title)?;
    let mut slot = binding.slot.lock();
    if slot.proposal.is_some() {
        return Err(PROPOSAL_ALREADY_REGISTERED.get(locale).to_string());
    }
    slot.proposal = Some(RequestProposal {
        title: title.to_string(),
        detail: args.detail.unwrap_or_default().trim().to_string(),
    });
    Ok(PROPOSAL_REGISTERED.get(locale).to_string())
}

// Fica no histórico do projeto e no card para que falhas do ambiente apareçam fora da conversa do agente.
pub(in crate::mcp::tools) fn report_problem(
    app: &AppHandle,
    binding: &Binding,
    args: ReportProblemArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    let problem = args.problem.trim();
    if problem.is_empty() {
        return Err(PROBLEM_EMPTY.get(locale).to_string());
    }
    let item_id = args
        .item_id
        .as_deref()
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .map(str::to_string)
        .or_else(|| binding.slot.lock().item_id.clone());
    check_item(app, binding.project_id, item_id.as_deref())?;
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    let agent = team.name_of(&binding.agent);
    let state = app.state::<DbState>();
    let db = state
        .require()
        .map_err(|error| refusal_or_system(locale, &error))?;
    let payload = serde_json::json!({ "problem": problem }).to_string();
    let now_ms =
        crate::orchestrator::now_millis().map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    db.record_orchestration_event(
        binding.project_id,
        PROBLEM_EVENT,
        Some(binding.agent.as_str()),
        item_id.as_deref(),
        &payload,
        now_ms as i64,
    )
    .map_err(|error| refusal_or_system(locale, &error))?;
    if let Some(item) = item_id.as_deref() {
        let activity = format(
            locale,
            PROBLEM_ACTIVITY,
            &[("agent", agent), ("problem", problem)],
        );
        db.add_card_activity(binding.project_id, item, &activity)
            .map_err(|error| refusal_or_system(locale, &error))?;
        crate::orchestrator::emit_backlog_changed(app, binding.project_id)
            .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    }
    if open_problem_decision(binding, locale, agent, problem)? {
        return Ok(PROBLEM_DECISION_OPENED.get(locale).to_string());
    }
    let message = format(
        locale,
        PROBLEM_NOTICE,
        &[("agent", agent), ("problem", problem)],
    );
    crate::orchestrator::emit(app, VokiaEvent::Error { message })
        .map_err(|_| SYSTEM_FAILURE.get(locale).to_string())?;
    Ok(PROBLEM_RECORDED.get(locale).to_string())
}

// O relato vira uma decisão no lugar do aviso efêmero. Com outra decisão já pendente no slot
// devolve false e o chamador cai no aviso, para o problema nunca ficar sem ser visto.
fn open_problem_decision(
    binding: &Binding,
    locale: Locale,
    agent: &str,
    problem: &str,
) -> Result<bool, String> {
    let mut slot = binding.slot.lock();
    if slot.decision.is_some() {
        return Ok(false);
    }
    let title = format(locale, PROBLEM_DECISION_TITLE, &[("agent", agent)]);
    let options = [
        PROBLEM_OPTION_SOLVE.get(locale),
        PROBLEM_OPTION_CONTINUE.get(locale),
    ];
    slot.decision = Some(SlotDecision::validated("escolha", &title, problem, options)?);
    Ok(true)
}

pub(in crate::mcp::tools) fn post_channel_message(
    app: &AppHandle,
    binding: &Binding,
    args: PostChannelArgs,
) -> ToolText {
    let locale = locale_from_app(app);
    // O aviso de um card pertence à thread dele; num canal ele chega sem o contexto do card.
    if binding.slot.lock().item_id.is_some() {
        return Err(text(locale, "commands.channels.cardSession").to_string());
    }
    post_agent_message(
        app,
        binding.project_id,
        &binding.agent,
        &args.channel,
        &args.text,
    )?;
    let posted = format(locale, "commands.channels.posted", &[("name", args.channel.trim())]);
    let team = app.state::<AgentRegistry>().team().map_err(|error| error.to_string())?;
    let mentioned: Vec<String> = mentioned_agents(&args.text, &team)
        .iter()
        .filter(|agent| **agent != binding.agent)
        .map(|agent| team.name_of(agent).to_string())
        .collect();
    if mentioned.is_empty() {
        return Ok(posted);
    }
    // Menção de agente não abre turno: sem o aviso ele promete ao usuário uma resposta que nunca chega.
    let warning = format(locale, "commands.channels.mentionDoesNotCall", &[("names", &mentioned.join(", "))]);
    Ok(format!("{posted} {warning}"))
}
