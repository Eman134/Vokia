use crate::agents::{canonical_agent_id, Team};

pub(crate) const PLAN_READY_MARKER: &str = "#plano-pronto";

pub(crate) fn contains_plan_ready(text: &str) -> bool {
    text.lines().any(|line| line.trim() == PLAN_READY_MARKER)
}
const ESTIMATE_MARKER: &str = "#estimativa";
const LOT_MARKER: &str = "#lote";
const SCRIPT_MARKER: &str = "#roteiro";
const RISK_MARKER: &str = "#risco";
const TAGS_MARKER: &str = "#etiquetas";
const LOT_FIELD_SEPARATOR: char = '|';
const SCRIPT_FIELD_SEPARATOR: char = '~';
const SCRIPT_WHO_FIELD: &str = "quem:";
const SCRIPT_AFTER_FIELD: &str = "apos:";
const SCRIPT_CONTEXT_FIELD: &str = "ctx:";
const SCRIPT_FILES_FIELD: &str = "arq:";
const SCRIPT_STEP_FIELD: &str = "passo:";
const SCRIPT_DONE_FIELD: &str = "pronto:";
const SCRIPT_LIMIT_FIELD: &str = "nao:";
const FILE_SEPARATOR: char = ',';
const DEPENDENCY_SEPARATOR: char = ',';
const NO_DEPENDENCY: u32 = 0;
const TASK_SEPARATOR: char = ';';
const TAG_SEPARATOR: char = ',';
const LINE_SEPARATOR: &str = "\n";

// Só lote concreto (`#lote 1|...`) conta: quem descreve o protocolo escreve `#lote <n>|` e não copia plano.
pub(crate) fn contains_plan_lot(text: &str) -> bool {
    text.match_indices(LOT_MARKER).any(|(start, _)| {
        let rest = text[start + LOT_MARKER.len()..].trim_start();
        let digits = rest.chars().take_while(char::is_ascii_digit).count();
        digits > 0 && rest[digits..].trim_start().starts_with(LOT_FIELD_SEPARATOR)
    })
}

// Front e backend leem a mesma regra: etapas pelo papel de cada agente do flow, `apos:` marca paralelo ou sequência.
pub fn plan_protocol_hint(locale: crate::i18n::Locale) -> &'static str {
    crate::i18n::text(locale, "planProposal.protocolHint")
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanLot {
    pub n: u32,
    pub title: String,
    pub meta: String,
    pub tasks: Vec<String>,
    // Agente responsável pela etapa, vindo do #roteiro de mesmo número.
    pub who: Option<String>,
    // Lotes que precisam concluir antes deste; None é o lote anterior, Some(vazio) começa junto do primeiro.
    pub after: Option<Vec<u32>>,
    pub script: LotScript,
}

// O que o #roteiro diz a quem executa a etapa: por quê (ctx), onde (arq), passos, pronto quando e limites.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LotScript {
    pub context: String,
    pub files: Vec<String>,
    pub steps: Vec<String>,
    pub done: Vec<String>,
    pub limits: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlanDraft {
    pub summary: String,
    pub estimate: String,
    pub lots: Vec<PlanLot>,
    pub risks: Vec<String>,
    pub tags: Vec<String>,
}

impl PlanDraft {
    // Lotes que cada lote espera concluir, na ordem do plano; sem `apos:` espera o lote anterior.
    pub fn dependencies(&self) -> Vec<(u32, Vec<u32>)> {
        self.lots
            .iter()
            .map(|lot| {
                let after = lot
                    .after
                    .clone()
                    .unwrap_or_else(|| if lot.n > 1 { vec![lot.n - 1] } else { Vec::new() });
                (lot.n, after)
            })
            .collect()
    }

    // Dependência só vale para lote anterior; isso impede ciclo e espera por etapa inexistente.
    pub fn dependency_refusal(&self) -> Option<String> {
        self.lots.iter().find_map(|lot| {
            let invalid = lot.after.iter().flatten().find(|dep| **dep >= lot.n)?;
            Some(format!("A etapa {} depende de apos:{invalid}, que não vem antes dela.", lot.n))
        })
    }
}

// O agente escreve no roteiro o nome que vê na tela; o plano guarda o id, que é o que as etapas e o flow conhecem.
pub(crate) fn with_agent_ids(text: &str, team: &Team) -> String {
    let resolve = |field: &str| {
        let name = field.trim_start().strip_prefix(SCRIPT_WHO_FIELD)?;
        Some(format!("{SCRIPT_WHO_FIELD}{}", team.named(name)?.as_str()))
    };
    let resolve_line = |line: &str| -> Option<String> {
        let (head, fields) = line.split_once(LOT_FIELD_SEPARATOR).filter(|(head, _)| head.trim_start().starts_with(SCRIPT_MARKER))?;
        let fields: Vec<String> = fields.split(SCRIPT_FIELD_SEPARATOR).map(|field| resolve(field).unwrap_or_else(|| field.to_string())).collect();
        Some(format!("{head}{LOT_FIELD_SEPARATOR}{}", fields.join(&SCRIPT_FIELD_SEPARATOR.to_string())))
    };
    text.split(LINE_SEPARATOR)
        .map(|line| resolve_line(line).unwrap_or_else(|| line.to_string()))
        .collect::<Vec<_>>()
        .join(LINE_SEPARATOR)
}

// Mesmo protocolo do parseProposal do front (planProposal.ts): linha sem marcador vai para o resumo.
pub fn parse_proposal(text: &str) -> PlanDraft {
    let mut draft = PlanDraft::default();
    let mut summary: Vec<&str> = Vec::new();
    let mut scripts: Vec<&str> = Vec::new();
    for raw in text.split(LINE_SEPARATOR) {
        let line = raw.trim();
        if line == PLAN_READY_MARKER {
            continue;
        }
        if let Some(rest) = line.strip_prefix(ESTIMATE_MARKER) {
            draft.estimate = rest.trim().to_string();
        } else if let Some(rest) = line.strip_prefix(LOT_MARKER) {
            let n = draft.lots.len() as u32 + 1;
            if let Some(lot) = parse_lot(rest, n) {
                draft.lots.push(lot);
            }
        } else if let Some(rest) = line.strip_prefix(SCRIPT_MARKER) {
            scripts.push(rest);
        } else if let Some(rest) = line.strip_prefix(RISK_MARKER) {
            let risk = rest.trim();
            if !risk.is_empty() {
                draft.risks.push(risk.to_string());
            }
        } else if let Some(rest) = line.strip_prefix(TAGS_MARKER) {
            draft.tags = split_trimmed(rest, TAG_SEPARATOR);
        } else {
            summary.push(raw);
        }
    }
    for script in scripts {
        let Some(parsed) = parse_script(script) else {
            continue;
        };
        if let Some(lot) = draft.lots.iter_mut().find(|lot| lot.n == parsed.n) {
            lot.who = parsed.who;
            lot.after = parsed.after;
            lot.script = parsed.script;
        }
    }
    draft.summary = summary.join(LINE_SEPARATOR).trim().to_string();
    draft
}

struct ParsedScript {
    n: u32,
    who: Option<String>,
    after: Option<Vec<u32>>,
    script: LotScript,
}

// `#roteiro <n>|quem:<agente>~...`: o número liga o roteiro ao lote; os demais campos seguem o front.
fn parse_script(rest: &str) -> Option<ParsedScript> {
    let (number, fields) = rest.trim().split_once(LOT_FIELD_SEPARATOR)?;
    let n = number.trim().parse::<u32>().ok()?;
    // passo, pronto e nao podem se repetir; os demais valem pela primeira ocorrência.
    let values = |prefix: &str| -> Vec<String> {
        fields
            .split(SCRIPT_FIELD_SEPARATOR)
            .map(str::trim)
            .filter_map(|field| field.strip_prefix(prefix))
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
            .collect()
    };
    let field_value = |prefix: &str| values(prefix).into_iter().next();
    let who = field_value(SCRIPT_WHO_FIELD).map(|who| canonical_agent_id(&who));
    let after = field_value(SCRIPT_AFTER_FIELD).map(|value| parse_dependencies(&value));
    let script = LotScript {
        context: field_value(SCRIPT_CONTEXT_FIELD).unwrap_or_default(),
        files: field_value(SCRIPT_FILES_FIELD)
            .map(|value| split_trimmed(&value, FILE_SEPARATOR))
            .unwrap_or_default(),
        steps: values(SCRIPT_STEP_FIELD),
        done: values(SCRIPT_DONE_FIELD),
        limits: values(SCRIPT_LIMIT_FIELD),
    };
    Some(ParsedScript { n, who, after, script })
}

// `apos:0` zera a lista: o lote começa junto do primeiro.
fn parse_dependencies(value: &str) -> Vec<u32> {
    value
        .split(DEPENDENCY_SEPARATOR)
        .filter_map(|part| part.trim().parse::<u32>().ok())
        .filter(|n| *n != NO_DEPENDENCY)
        .collect()
}

fn parse_lot(rest: &str, n: u32) -> Option<PlanLot> {
    let mut fields: Vec<&str> = rest.split(LOT_FIELD_SEPARATOR).map(str::trim).collect();
    if fields.first().is_some_and(|first| is_lot_number(first)) {
        fields.remove(0);
    }
    let title = fields.first().copied().unwrap_or_default();
    if title.is_empty() {
        return None;
    }
    Some(PlanLot {
        n,
        title: title.to_string(),
        meta: fields.get(1).copied().unwrap_or_default().to_string(),
        tasks: split_trimmed(fields.get(2).copied().unwrap_or_default(), TASK_SEPARATOR),
        ..PlanLot::default()
    })
}

fn is_lot_number(field: &str) -> bool {
    !field.is_empty() && field.chars().all(|c| c.is_ascii_digit())
}

fn split_trimmed(text: &str, separator: char) -> Vec<String> {
    text.split(separator)
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

#[cfg(test)]
#[path = "../tests/plan_proposal_tests.rs"]
mod tests;
