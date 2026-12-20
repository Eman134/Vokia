use super::questions::reply_questions;
use super::NEXT_STEP_MAX_CHARS;

// Resposta curta, em pt ou en, que anuncia trabalho sem tê-lo feito; perguntas reais e pedidos de aprovação não contam.
pub fn detect_next_step_announcement(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().count() > NEXT_STEP_MAX_CHARS {
        return false;
    }

    let normalized = normalize_for_match(trimmed);
    if normalized.is_empty() {
        return false;
    }

    // Exceção 1: espera explícita por aprovação ou confirmação humana.
    if contains_approval_wait(&normalized) {
        return false;
    }

    // Exceção 2: perguntas reais esperando decisão humana.
    if trimmed.contains('?') {
        if is_decision_question(&normalized) {
            return false;
        }
        return is_trivial_continue_question(&normalized);
    }

    if is_choice_prompt(&normalized) {
        return false;
    }

    NEXT_STEP_PATTERNS
        .iter()
        .any(|pattern| normalized.contains(pattern))
}

pub fn is_waiting_for_human(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() || crate::plan_proposal::contains_plan_ready(trimmed) {
        return false;
    }
    let normalized = normalize_for_match(trimmed);
    if contains_approval_wait(&normalized) || is_choice_prompt(&normalized) {
        return true;
    }
    !reply_questions(trimmed).is_empty() && !is_trivial_continue_question(&normalized)
}

pub fn is_approval_wait(text: &str) -> bool {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return false;
    }
    contains_approval_wait(&normalize_for_match(trimmed))
}

const APPROVAL_WAIT_PATTERNS: &[&str] = &[
    "se voce aprovar",
    "se aprovar",
    "aguardando sua confirmacao",
    "aguardando confirmacao",
    "aguardo sua confirmacao",
    "aguardo confirmacao",
    "aguardando sua aprovacao",
    "aguardando aprovacao",
    "aguardo sua aprovacao",
    "aguardo aprovacao",
    "aguardando seu ok",
    "aguardo seu ok",
    "aguardando sua resposta",
    "aguardo sua resposta",
    "aguardando sua decisao",
    "aguardo sua decisao",
    "se voce concordar",
    "me confirme",
    "por favor confirme",
    "confirme se",
    "pode confirmar",
    "antes de prosseguir, confirme",
    "antes de continuar, confirme",
    "if you approve",
    "once you approve",
    "waiting for your confirmation",
    "awaiting your confirmation",
    "waiting for your approval",
    "awaiting your approval",
    "waiting for your response",
    "please confirm",
    "let me know if you want",
    "let me know how you",
    "let me know which",
];

const CHOICE_PROMPT_PATTERNS: &[&str] = &[
    "qual opcao voce prefere",
    "escolha uma opcao",
    "por favor escolha",
    "please choose",
    "which option do you prefer",
    "which approach do you prefer",
];

const TRIVIAL_CONTINUE_QUESTIONS: &[&str] = &[
    "shall i continue?",
    "should i continue?",
    "shall i proceed?",
    "should i proceed?",
    "want me to continue?",
    "would you like me to continue?",
    "do you want me to continue?",
    "do you want me to proceed?",
    "posso continuar?",
    "devo continuar?",
    "quer que eu continue?",
    "quer que eu prossiga?",
    "posso prosseguir?",
    "devo prosseguir?",
];

const DECISION_QUESTION_MARKERS: &[&str] = &[
    " ou ",
    " or ",
    "prefere",
    "prefer",
    "qual ",
    "quais ",
    "which ",
    "what should ",
    "remover",
    "deletar",
    "apagar",
    "excluir",
    "delete",
    "remove",
    "manter",
    "compatibilidade",
    "opcao",
    "option",
    "aprova",
    "approve",
    "confirma",
    "confirm",
];

const NEXT_STEP_PATTERNS: &[&str] = &[
    // PT-BR
    "agora vou ",
    "vou agora ",
    "deixa eu ",
    "deixe-me ",
    "deixe me ",
    "vou rodar",
    "vou executar",
    "vou verificar",
    "vou checar",
    "vou conferir",
    "vou corrigir",
    "vou ajustar",
    "vou implementar",
    "vou atualizar",
    "vou testar",
    "vou investigar",
    "vou analisar",
    "vou ler ",
    "vou abrir ",
    "vou editar",
    "vou criar ",
    "vou aplicar",
    "vou continuar",
    "vou prosseguir",
    "vou fazer ",
    "vou procurar",
    "vou buscar",
    "vou validar",
    "vou compilar",
    "em seguida vou ",
    "na sequencia vou ",
    "proximo passo:",
    "o proximo passo e",
    // EN
    "let me now ",
    "let me run",
    "let me check",
    "let me verify",
    "let me test",
    "let me fix",
    "let me inspect",
    "let me look",
    "let me read",
    "let me update",
    "let me edit",
    "let me implement",
    "let me investigate",
    "let me apply",
    "let me continue",
    "let me proceed",
    "now i'll ",
    "now i will ",
    "i'll now ",
    "i will now ",
    "i'm going to ",
    "i am going to ",
    "i'll run",
    "i'll check",
    "i'll verify",
    "i'll fix",
    "i'll test",
    "i'll implement",
    "i'll update",
    "i'll edit",
    "i'll inspect",
    "i'll investigate",
    "i'll continue",
    "i'll proceed",
    "next, i'll ",
    "next i'll ",
    "next, i will ",
    "next i will ",
    "next step:",
];

fn contains_approval_wait(normalized: &str) -> bool {
    APPROVAL_WAIT_PATTERNS
        .iter()
        .any(|pattern| normalized.contains(pattern))
}

fn is_choice_prompt(normalized: &str) -> bool {
    CHOICE_PROMPT_PATTERNS
        .iter()
        .any(|pattern| normalized.contains(pattern))
}

fn is_decision_question(normalized: &str) -> bool {
    DECISION_QUESTION_MARKERS
        .iter()
        .any(|marker| normalized.contains(marker))
}

fn is_trivial_continue_question(normalized: &str) -> bool {
    TRIVIAL_CONTINUE_QUESTIONS
        .iter()
        .any(|question| normalized.ends_with(question) || normalized == *question)
}

pub(super) fn normalize_for_match(text: &str) -> String {
    let mut folded = String::with_capacity(text.len());
    for ch in text.chars() {
        for lower in ch.to_lowercase() {
            let mapped = match lower {
                'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
                'é' | 'è' | 'ê' | 'ë' => 'e',
                'í' | 'ì' | 'î' | 'ï' => 'i',
                'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
                'ú' | 'ù' | 'û' | 'ü' => 'u',
                'ç' => 'c',
                'ñ' => 'n',
                '’' | '‘' => '\'',
                other => other,
            };
            folded.push(mapped);
        }
    }
    folded
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}
