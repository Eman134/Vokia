use serde::Deserialize;

use crate::events::DecisionQuestion;
use crate::i18n::{format, text, Locale};

use super::error::FlowError;

const ANSWER_SEPARATOR: &str = ", ";

// Resposta de uma pergunta como a interface envia: as opções marcadas e o texto livre, que se somam.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QuestionAnswer {
    #[serde(default)]
    selected: Vec<String>,
    #[serde(default)]
    text: String,
}

// Valida antes de fechar a decisão: resposta inválida devolve erro com a rodada ainda aberta.
pub(super) fn answers_text(
    locale: Locale,
    title: &str,
    questions: &[DecisionQuestion],
    answer: &str,
) -> Result<String, FlowError> {
    let invalid = |reason: String| FlowError::InvalidAnswer(reason);
    let answers: Vec<QuestionAnswer> = serde_json::from_str(answer)
        .map_err(|error| invalid(format(locale, "planning.answerNotJson", &[("error", &error.to_string())])))?;
    if answers.len() != questions.len() {
        return Err(invalid(format(
            locale,
            "planning.answerCountMismatch",
            &[("expected", &questions.len().to_string()), ("got", &answers.len().to_string())],
        )));
    }
    let mut lines = vec![format(locale, "planning.answersHeader", &[("title", title)])];
    for (index, (question, answer)) in questions.iter().zip(&answers).enumerate() {
        let number = (index + 1).to_string();
        if let Some(unknown) = answer.selected.iter().find(|choice| !question.options.contains(choice)) {
            return Err(invalid(format(
                locale,
                "planning.answerUnknownOption",
                &[("n", &number), ("option", unknown)],
            )));
        }
        if !question.multi && answer.selected.len() > 1 {
            return Err(invalid(format(locale, "planning.answerSingleChoice", &[("n", &number)])));
        }
        lines.push(format(
            locale,
            "planning.answerLine",
            &[("n", &number), ("question", &question.title), ("answer", &answer_summary(locale, answer))],
        ));
    }
    Ok(lines.join("\n"))
}

fn answer_summary(locale: Locale, answer: &QuestionAnswer) -> String {
    let mut parts = answer.selected.clone();
    let typed = answer.text.trim();
    if !typed.is_empty() {
        parts.push(format(locale, "planning.answerTyped", &[("text", typed)]));
    }
    if parts.is_empty() {
        return text(locale, "planning.answerSkipped").to_string();
    }
    parts.join(ANSWER_SEPARATOR)
}
