use std::sync::{Arc, Mutex, MutexGuard};

use crate::agents::Agent;
use crate::events::{DecisionKind, DecisionQuestion, RequestProposal};
use crate::i18n::{format, text, Locale};
use crate::orchestrator::continuation::question_count;
use crate::orchestrator::plan_approval::PLAN_OPTIONS;
use crate::task::Change;

use super::tools::decision_kind_names;

const DECISION_EMPTY_TITLE: &str = "O título da decisão não pode ser vazio.";
const DECISION_CHOICE_WITHOUT_OPTIONS: &str = "Uma decisão do tipo escolha precisa de opções.";
pub const MAX_QUESTIONS_PER_ROUND: usize = 8;
const DECISION_TITLE_MAX_CHARS: usize = 120;
const DECISION_DETAIL_MAX_CHARS: usize = 600;
const MIN_MULTI_OPTIONS: usize = 2;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlotDecision {
    pub kind: DecisionKind,
    pub title: String,
    pub detail: String,
    pub options: Vec<String>,
    pub questions: Vec<DecisionQuestion>,
}

impl SlotDecision {
    // Mesma regra para request_decision e para o marcador #decisao: escolha sem opções não tem como ser respondida.
    pub fn validated<'a>(
        kind: &str,
        title: &str,
        detail: &str,
        options: impl IntoIterator<Item = &'a str>,
    ) -> Result<SlotDecision, String> {
        let kind = DecisionKind::parse(kind.trim()).ok_or_else(|| {
            format!(
                "Tipo de decisão inválido. Use um destes: {}.",
                decision_kind_names().join(", ")
            )
        })?;
        let title = title.trim();
        if title.is_empty() {
            return Err(DECISION_EMPTY_TITLE.to_string());
        }
        let options: Vec<String> = options
            .into_iter()
            .map(str::trim)
            .filter(|option| !option.is_empty())
            .map(str::to_string)
            .collect();
        if kind == DecisionKind::Escolha && options.is_empty() {
            return Err(DECISION_CHOICE_WITHOUT_OPTIONS.to_string());
        }
        // O app compara a resposta do plano com textos fixos: opções do agente seriam ignoradas na resposta.
        let options = match kind {
            DecisionKind::Plano => PLAN_OPTIONS.iter().map(|option| option.to_string()).collect(),
            // Sem opções, a tela mostra as duas fixas no idioma do usuário.
            DecisionKind::FastPath => Vec::new(),
            _ => options,
        };
        Ok(SlotDecision {
            kind,
            title: title.to_string(),
            detail: detail.trim().to_string(),
            options,
            questions: Vec::new(),
        })
    }

    // O app reconhece a promoção pela resposta: as opções da avaliação do pedido não são do agente.
    pub fn with_fast_path_options(mut self, locale: Locale) -> SlotDecision {
        if self.kind == DecisionKind::FastPath {
            self.options = ["mcpResults.fastPathRun", "mcpResults.fastPathPromote"]
                .map(|key| text(locale, key).to_string())
                .to_vec();
        }
        self
    }

    // Rodada de perguntas: o usuário responde todas num cartão e o agente recebe as respostas juntas.
    pub fn with_questions(mut self, questions: Vec<DecisionQuestion>, locale: Locale) -> Result<SlotDecision, String> {
        if questions.is_empty() {
            return Ok(self);
        }
        if self.kind != DecisionKind::Pergunta {
            return Err(text(locale, "mcpResults.questionsNeedPergunta").to_string());
        }
        if questions.len() > MAX_QUESTIONS_PER_ROUND {
            return Err(format(
                locale,
                "mcpResults.questionsTooMany",
                &[("max", &MAX_QUESTIONS_PER_ROUND.to_string())],
            ));
        }
        self.questions = questions
            .into_iter()
            .enumerate()
            .map(|(index, question)| validated_question(index + 1, question, locale))
            .collect::<Result<_, _>>()?;
        Ok(self)
    }

    // Formato que o agente segue ao pedir decisão: título curto, contexto breve e cada pergunta num item de
    // `questions`. A recusa explica o formato, e o agente refaz a chamada na mesma resposta.
    pub fn concise(self, locale: Locale) -> Result<SlotDecision, String> {
        let too_long = self.title.chars().count() > DECISION_TITLE_MAX_CHARS
            || self.detail.chars().count() > DECISION_DETAIL_MAX_CHARS;
        if too_long {
            return Err(format(
                locale,
                "mcpResults.decisionTooLong",
                &[("title", &DECISION_TITLE_MAX_CHARS.to_string()), ("detail", &DECISION_DETAIL_MAX_CHARS.to_string())],
            ));
        }
        let asked_in_text = question_count(&format!("{}\n{}", self.title, self.detail));
        if self.questions.is_empty() && asked_in_text > 1 {
            return Err(text(locale, "mcpResults.decisionQuestionsInText").to_string());
        }
        Ok(self)
    }
}

fn validated_question(number: usize, question: DecisionQuestion, locale: Locale) -> Result<DecisionQuestion, String> {
    let number = number.to_string();
    let title = question.title.trim().to_string();
    if title.is_empty() {
        return Err(format(locale, "mcpResults.questionEmptyTitle", &[("n", &number)]));
    }
    let options: Vec<String> = question
        .options
        .iter()
        .map(|option| option.trim())
        .filter(|option| !option.is_empty())
        .map(str::to_string)
        .collect();
    if question.multi && options.len() < MIN_MULTI_OPTIONS {
        return Err(format(locale, "mcpResults.questionMultiWithoutOptions", &[("n", &number)]));
    }
    let recommended = question
        .recommended
        .map(|recommended| recommended.trim().to_string())
        .filter(|recommended| !recommended.is_empty());
    if let Some(recommended) = &recommended {
        if !options.contains(recommended) {
            return Err(format(
                locale,
                "mcpResults.questionUnknownRecommended",
                &[("n", &number), ("recommended", recommended)],
            ));
        }
    }
    Ok(DecisionQuestion {
        title,
        options,
        multi: question.multi,
        recommended,
    })
}

// O que as chamadas de variável aceitaram na troca: alimenta o feed e a contagem de avanço da meta.
#[derive(Debug, Default)]
pub struct VariableEffects {
    pub accepted: Vec<Change>,
    pub created_variable: bool,
    pub changed_value: bool,
}

impl VariableEffects {
    fn absorb(&mut self, other: VariableEffects) {
        self.accepted.extend(other.accepted);
        self.created_variable |= other.created_variable;
        self.changed_value |= other.changed_value;
    }
}

// Tipo, evento e item que a ferramenta `delegate` informou junto do pedido; `notify` marca só um aviso.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DelegationIntent {
    pub kind: Option<String>,
    pub event: Option<String>,
    pub item_id: Option<String>,
    pub ping_seconds: Option<u64>,
    pub notify: bool,
}

const CONSULT_KINDS: [&str; 2] = ["pesquisar", "revisar"];

// Pesquisa e parecer são insumo de quem pediu; os demais tipos passam o trabalho adiante.
pub(crate) fn is_consult_kind(kind: Option<&str>) -> bool {
    kind.is_some_and(|kind| CONSULT_KINDS.contains(&kind))
}

// Uma chamada de `delegate` aceita na resposta; cada uma vira uma entrega independente.
#[derive(Clone, Debug)]
pub struct Delegation {
    pub agent: Agent,
    pub request: String,
    pub intent: DelegationIntent,
}

impl Delegation {
    // Mesmo agente, item e tipo: a nova delegação substitui esta em vez de ocupar outra vaga.
    pub fn same_slot(&self, agent: &Agent, intent: &DelegationIntent) -> bool {
        self.agent == *agent && self.intent.item_id == intent.item_id && self.intent.kind == intent.kind
    }
}

#[derive(Debug, Default)]
pub struct SlotState {
    pub item_id: Option<String>,
    pub channel_id: Option<i64>,
    pub user_request: Option<String>,
    pub variables_enabled: bool,
    pub confirmations: Vec<String>,
    pub changed: bool,
    pub decision: Option<SlotDecision>,
    pub proposal: Option<RequestProposal>,
    pub delegations: Vec<Delegation>,
    pub variables: VariableEffects,
}

// O que a troca deixou para o orquestrador.
#[derive(Debug, Default)]
pub struct ExchangeOutcome {
    pub confirmations: Vec<String>,
    pub decision: Option<SlotDecision>,
    pub proposal: Option<RequestProposal>,
    pub delegations: Vec<Delegation>,
    pub variables: VariableEffects,
}

impl ExchangeOutcome {
    // Várias tentativas da mesma pergunta (sessão que caiu e reabriu) somam o que cada uma deixou.
    pub fn absorb(&mut self, other: ExchangeOutcome) {
        self.confirmations.extend(other.confirmations);
        self.decision = other.decision.or(self.decision.take());
        self.proposal = other.proposal.or(self.proposal.take());
        // A tentativa nova soma às anteriores; só a delegação do mesmo agente, item e tipo é substituída.
        for delegation in other.delegations {
            match self
                .delegations
                .iter()
                .position(|known| known.same_slot(&delegation.agent, &delegation.intent))
            {
                Some(index) => self.delegations[index] = delegation,
                None => self.delegations.push(delegation),
            }
        }
        self.variables.absorb(other.variables);
    }
}

// A sessão viva atravessa várias trocas; o slot guarda só o que muda de uma para a outra.
#[derive(Clone, Debug, Default)]
pub struct ExchangeSlot(Arc<Mutex<SlotState>>);

impl ExchangeSlot {
    pub fn begin(&self, item_id: Option<&str>, channel_id: Option<i64>, user_request: Option<&str>) {
        *self.lock() = SlotState {
            item_id: item_id.map(str::to_string),
            channel_id,
            user_request: user_request.map(str::to_string),
            ..SlotState::default()
        };
    }

    // Só a troca de uma tarefa com variáveis aceita `set_variable`.
    pub fn enable_variables(&self) {
        self.lock().variables_enabled = true;
    }

    pub fn end(&self) -> ExchangeOutcome {
        let mut state = self.lock();
        state.item_id = None;
        state.channel_id = None;
        state.changed = false;
        state.variables_enabled = false;
        ExchangeOutcome {
            confirmations: std::mem::take(&mut state.confirmations),
            decision: state.decision.take(),
            proposal: state.proposal.take(),
            delegations: std::mem::take(&mut state.delegations),
            variables: std::mem::take(&mut state.variables),
        }
    }

    pub fn lock(&self) -> MutexGuard<'_, SlotState> {
        self.0
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}
