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
mod tests {
    use super::*;
    use super::super::super::validation::VALIDATION_RETURN;

    #[test]
    fn devolucao_sem_motivo_exige_texto_nao_vazio() {
        assert!(answers_without_motive(VALIDATION_RETURN, VALIDATION_RETURN));
        assert!(answers_without_motive(&format!("{VALIDATION_RETURN}:   "), VALIDATION_RETURN));
        assert!(!answers_without_motive(&format!("{VALIDATION_RETURN}: faltou teste"), VALIDATION_RETURN));
        assert!(!answers_without_motive("Concluir", VALIDATION_RETURN));
    }

    #[test]
    fn ajuste_de_etapa_sem_motivo_e_recusado_e_aprovar_segue() {
        use super::super::super::checkpoint::{CHECKPOINT_ADJUST, CHECKPOINT_APPROVE};
        assert!(answers_without_motive(CHECKPOINT_ADJUST, CHECKPOINT_ADJUST));
        assert!(answers_without_motive(&format!("{CHECKPOINT_ADJUST}: "), CHECKPOINT_ADJUST));
        assert!(!answers_without_motive(&format!("{CHECKPOINT_ADJUST}: cenas mais curtas"), CHECKPOINT_ADJUST));
        assert!(!answers_without_motive(CHECKPOINT_APPROVE, CHECKPOINT_ADJUST));
    }

    #[test]
    fn limit_decision_usa_titulo_da_politica_e_motivo() {
        let decision = limit_decision("teto de 2 passagens".to_string());
        assert!(matches!(decision.kind, DecisionKind::Pergunta));
        assert_eq!(decision.title, policy::LIMIT_TITLE);
        assert_eq!(decision.detail, "teto de 2 passagens");
        assert!(decision.options.is_empty());
    }

    #[test]
    fn parallel_definition_isola_participante_sem_alternancia() {
        let agent = Agent::lumen();
        let def = parallel_definition(&agent, "Revisar PR".to_string(), Vec::new());
        assert_eq!(def.participants, vec![agent]);
        assert_eq!(def.objetivo, "Revisar PR");
        assert!(!def.alternate);
        assert!(!def.verify);
    }
}
