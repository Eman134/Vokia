use crate::agents::Agent;
use crate::claude::{TurnActivity, TurnUsage};
use crate::events::{RequestProposal, Speaker};
use crate::mcp::{Delegation, DelegationIntent};
use crate::orchestration::policy::Passage;
use crate::task::{Change, TaskDefinition};

use super::exchange::Exchange;
use super::super::emit::{
    emit_message, MessageScope,
};
use super::super::error::FlowError;
use super::super::prompts::{
    alternate_instruction, rejection_prefix,
};

pub(in crate::orchestrator) fn first_speaker(definition: &TaskDefinition, origin: &Agent) -> Agent {
    definition
        .participants
        .first()
        .cloned()
        .unwrap_or_else(|| origin.clone())
}

pub(super) struct Turn {
    pub(super) speaker: Agent,
    pub(super) base: String,
    pub(super) rejection: Option<String>,
    pub(super) received: String,
    pub(super) requesters: Vec<Agent>,
}

impl Turn {
    pub(super) fn new(speaker: Agent, base: &str, received: &str, requesters: Vec<Agent>) -> Self {
        Self {
            speaker,
            base: base.to_string(),
            rejection: None,
            received: received.to_string(),
            requesters,
        }
    }

    pub(super) fn first(
        definition: &TaskDefinition,
        origin: &Agent,
        request: &str,
        locale: crate::i18n::Locale,
    ) -> Self {
        let speaker = first_speaker(definition, origin);
        let base = crate::i18n::format(locale, "prompts.userRequest", &[("request", request)]);
        Self::new(speaker, &base, request, Vec::new())
    }

    pub(super) fn instruction(&self, locale: crate::i18n::Locale) -> String {
        match &self.rejection {
            Some(motive) => format!("{}{motive}. {}", rejection_prefix(locale), self.base),
            None => self.base.clone(),
        }
    }
}

// Sem revezamento, a resposta do helper fica na linha dele para quem pediu e não volta como turno.
pub(super) fn next_turn(
    definition: &TaskDefinition,
    turn: &Turn,
    feed: &str,
    delegation: Option<&(Agent, String)>,
    locale: crate::i18n::Locale,
) -> Option<Turn> {
    let speaker = turn.speaker.clone();
    if definition.alternate {
        let agent = next_participant(&definition.participants, &speaker);
        return Some(Turn::new(
            agent,
            alternate_instruction(locale),
            feed,
            Vec::new(),
        ));
    }
    let (helper, request) = delegation?;
    let mut requesters = turn.requesters.clone();
    requesters.push(speaker);
    Some(Turn::new(helper.clone(), request, request, requesters))
}

// Fora do modo alternado, o fim da cadeia entrega ao usuário; falas intermediárias respondem ao requisitante.
pub(super) fn speech_recipient(definition: &TaskDefinition, turn: &Turn, next: Option<&Turn>) -> Speaker {
    if definition.alternate {
        return next.map_or(Speaker::User, |next| Speaker::from(next.speaker.clone()));
    }
    if next.is_none() {
        return Speaker::User;
    }
    turn.requesters
        .last()
        .cloned()
        .map_or(Speaker::User, Speaker::from)
}

pub(super) fn final_recipient(
    definition: &TaskDefinition,
    turn: &Turn,
    next: Option<&Turn>,
    _reply_to: Option<&Agent>,
) -> Speaker {
    speech_recipient(definition, turn, next)
}

pub(super) fn next_participant(participants: &[Agent], speaker: &Agent) -> Agent {
    let index = participants
        .iter()
        .position(|agent| agent == speaker)
        .map_or(0, |index| index + 1);
    participants[index % participants.len()].clone()
}

pub(super) fn feed_text(visible: &str, accepted: &[Change]) -> Option<String> {
    if !visible.is_empty() {
        return Some(visible.to_string());
    }
    match accepted {
        [only] => only.feed(),
        _ => None,
    }
}

// Um turno delega no máximo uma vez: pedido igual pela ferramenta e pela linha `@Nome:` conta uma vez,
// e a ferramenta vale se os dois divergirem. Em tarefa alternada o revezamento já decide quem fala.
// Delegações registradas valem; sem nenhuma, a linha `@Nome:` do texto vira uma. No modo alternado ninguém é delegado.
pub(super) fn resolve_delegations(
    registered: Vec<Delegation>,
    from_text: Option<(Agent, String)>,
    alternate: bool,
) -> Vec<Delegation> {
    if alternate {
        return Vec::new();
    }
    if registered.is_empty() {
        return from_text
            .map(|(agent, request)| Delegation {
                agent,
                request,
                intent: DelegationIntent::default(),
            })
            .into_iter()
            .collect();
    }
    registered
}

// Saída de um turno que vai a um agente; `intent` guarda o item, o evento e o ping pedidos para ela.
pub(super) struct Branch {
    pub(super) to: Agent,
    pub(super) request: String,
    pub(super) passage: Passage,
    pub(super) intent: DelegationIntent,
}

pub(super) fn with_confirmations(feed: Option<String>, confirmations: &[String]) -> Option<String> {
    if confirmations.is_empty() {
        return feed;
    }
    let lines = confirmations.join("\n");
    Some(match feed {
        Some(text) => format!("{text}\n\n{lines}"),
        None => lines,
    })
}

// Atividade, proposta e uso acompanham só a primeira mensagem do turno; `take` garante isso.
#[derive(Default)]
pub(super) struct Attachments {
    pub(super) activity: Option<TurnActivity>,
    pub(super) proposal: Option<RequestProposal>,
    pub(super) usage: Option<TurnUsage>,
}

impl Attachments {
    pub(super) fn take(&mut self) -> Self {
        std::mem::take(self)
    }

    pub(super) fn usage_only(&self) -> Self {
        Self {
            usage: self.usage.clone(),
            ..Self::default()
        }
    }
}

pub(super) fn say(
    exchange: &Exchange<'_>,
    transcript: &mut Vec<String>,
    from: &Agent,
    to: Speaker,
    text: &str,
    item_id: Option<&str>,
    attachments: Attachments,
) -> Result<(), FlowError> {
    let scope = MessageScope {
        channel_id: exchange.channel_id,
        item_id,
    };
    emit_message(
        exchange.app,
        exchange.key.project_id,
        Speaker::from(from.clone()),
        to,
        text,
        scope,
        attachments.activity,
        attachments.proposal,
        attachments.usage,
    )?;
    transcript.push(format!(
        "{}: {text}",
        crate::orchestration::instances::display_name(exchange.team, from)
    ));
    Ok(())
}
