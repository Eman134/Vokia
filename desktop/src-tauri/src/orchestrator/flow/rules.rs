//! Regras puras de decisão e construção de fluxo (sem `AppHandle` nem banco).

use crate::agents::Agent;
use crate::events::DecisionKind;
use crate::mcp::SlotDecision;
use crate::orchestration::policy;
use crate::task::{TaskDefinition, TaskKind, Variable};

pub(super) fn answers_without_motive(answer: &str, prefix: &str) -> bool {
    answer
        .strip_prefix(prefix)
        .is_some_and(|rest| rest.trim_start_matches(':').trim().is_empty())
}

const OPTION_REPLY_EXTRA_WORDS: usize = 4;

// Sem opções qualquer resposta serve; com opções, só o texto curto que cita exatamente uma delas.
pub(super) fn reply_answers_options(options: &[String], reply: &str) -> bool {
    if options.is_empty() {
        return true;
    }
    let reply = normalized_words(reply);
    let cited = options
        .iter()
        .map(|option| normalized_words(option))
        .filter(|option| {
            !option.is_empty()
                && reply.len() <= option.len() + OPTION_REPLY_EXTRA_WORDS
                && reply.windows(option.len()).any(|window| window == option.as_slice())
        })
        .count();
    cited == 1
}

fn normalized_words(text: &str) -> Vec<String> {
    text.split(|ch: char| !ch.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect()
}

// Estouro de limite do mapa vira decisão do usuário, com o motivo da política.
pub(super) fn limit_decision(motive: String) -> SlotDecision {
    SlotDecision {
        kind: DecisionKind::Pergunta,
        title: policy::LIMIT_TITLE.to_string(),
        detail: motive,
        options: Vec::new(),
        questions: Vec::new(),
    }
}

pub(super) fn parallel_definition(
    agent: &Agent,
    objective: String,
    variables: Vec<Variable>,
) -> TaskDefinition {
    TaskDefinition {
        kind: TaskKind::Demanda,
        nova_tarefa: false,
        objetivo: objective,
        criterion: String::new(),
        verify: false,
        participants: vec![agent.clone()],
        alternate: false,
        variables,
        stop: None,
    }
}

#[cfg(test)]
#[path = "../../../tests/flow_rules_tests.rs"]
mod tests;
