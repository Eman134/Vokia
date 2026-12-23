use crate::i18n::{self, Locale};
use crate::providers::ModelTier;

use super::super::economy_config::is_effort;

pub(super) const UNCHANGED: &str = "-";
const MARKER_VERDICT_PT: &str = "#veredito";
const MARKER_VERDICT_EN: &str = "#verdict";
const MARKER_STAGE_PT: &str = "#etapa";
const MARKER_STAGE_EN: &str = "#stage";
const MARKER_BUG: &str = "#bug";
const MARKER_IMPROVEMENT_PT: &str = "#melhoria";
const MARKER_IMPROVEMENT_EN: &str = "#improvement";
const MARKER_ACTION_PT: &str = "#acao";
const MARKER_ACTION_PT_ACCENT: &str = "#ação";
const MARKER_ACTION_EN: &str = "#action";
const STAGE_FIELDS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Follow,
    Adjust,
    Escalate,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct StageAdvice {
    pub n: u32,
    pub tier: Option<ModelTier>,
    pub effort: Option<String>,
    pub reason: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Advice {
    pub verdict: Verdict,
    pub summary: String,
    pub stages: Vec<StageAdvice>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DelegationVerdict {
    Approve,
    NeedsFix,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DelegationReview {
    pub verdict: DelegationVerdict,
    pub summary: String,
    pub bugs: Vec<String>,
    pub improvements: Vec<String>,
    pub actions: Vec<String>,
}

impl DelegationReview {
    pub(crate) fn formatted_feedback(&self, locale: Locale) -> String {
        let mut sections = Vec::new();
        if !self.summary.is_empty() {
            sections.push(self.summary.clone());
        }
        if !self.bugs.is_empty() {
            let header = i18n::text(locale, "orchestrator.advisor.findings.bugs");
            let items = self.bugs.iter().map(|b| format!("- {b}")).collect::<Vec<_>>().join("\n");
            sections.push(format!("{header}\n{items}"));
        }
        if !self.improvements.is_empty() {
            let header = i18n::text(locale, "orchestrator.advisor.findings.improvements");
            let items = self.improvements.iter().map(|i| format!("- {i}")).collect::<Vec<_>>().join("\n");
            sections.push(format!("{header}\n{items}"));
        }
        if !self.actions.is_empty() {
            let header = i18n::text(locale, "orchestrator.advisor.findings.actions");
            let items = self.actions.iter().map(|a| format!("- {a}")).collect::<Vec<_>>().join("\n");
            sections.push(format!("{header}\n{items}"));
        }
        sections.join("\n\n")
    }
}

fn strip_ci_prefix<'a>(line: &'a str, prefixes: &[&str]) -> Option<&'a str> {
    let lower = line.to_lowercase();
    for prefix in prefixes {
        if lower.starts_with(prefix) {
            let byte_len = prefix.len();
            if line.is_char_boundary(byte_len) {
                return Some(&line[byte_len..]);
            }
        }
    }
    None
}

fn parse_tier(raw: &str) -> Option<ModelTier> {
    serde_json::from_value(serde_json::Value::String(raw.trim().to_ascii_lowercase())).ok()
}

fn parse_verdict(raw: &str) -> Option<Verdict> {
    match raw.trim().to_lowercase().as_str() {
        "seguir" | "follow" | "aprovar" | "approve" => Some(Verdict::Follow),
        "ajustar" | "adjust" | "corrigir" | "fix" | "reprovar" | "reject" => Some(Verdict::Adjust),
        "escalar" | "escalate" => Some(Verdict::Escalate),
        _ => None,
    }
}

fn parse_delegation_verdict(raw: &str) -> Option<DelegationVerdict> {
    match raw.trim().to_lowercase().as_str() {
        "aprovar" | "aprovado" | "seguir" | "approve" | "approved" | "follow" => {
            Some(DelegationVerdict::Approve)
        }
        "corrigir" | "ajustar" | "reprovar" | "escalar" | "fix" | "adjust" | "reject" | "escalate" => {
            Some(DelegationVerdict::NeedsFix)
        }
        _ => None,
    }
}

// `#veredito seguir|ajustar|escalar <resumo>` e uma `#etapa <n>|<nível>|<esforço>|<motivo>` por etapa; "-" deixa o campo como está.
// Linha ilegível, etapa que não existe no plano ou sem nada a mudar é descartada; sem veredito válido, não há conselho.
pub(crate) fn parse_advice(text: &str, valid_stages: &[u32]) -> Option<Advice> {
    let mut verdict = None;
    let mut summary = String::new();
    let mut stages: Vec<StageAdvice> = Vec::new();
    for line in text.lines().map(str::trim) {
        if let Some(rest) = strip_ci_prefix(line, &[MARKER_VERDICT_PT, MARKER_VERDICT_EN]) {
            let (word, tail) = rest.trim().split_once(char::is_whitespace).unwrap_or((rest.trim(), ""));
            if let Some(parsed) = parse_verdict(word) {
                verdict = Some(parsed);
                summary = tail.trim().to_string();
            }
        } else if let Some(rest) = strip_ci_prefix(line, &[MARKER_STAGE_PT, MARKER_STAGE_EN]) {
            let fields: Vec<&str> = rest.trim().splitn(STAGE_FIELDS, '|').map(str::trim).collect();
            let [n, tier, effort, reason] = fields[..] else { continue };
            let Ok(n) = n.parse::<u32>() else { continue };
            if !valid_stages.contains(&n) || stages.iter().any(|stage| stage.n == n) {
                continue;
            }
            let tier = (tier != UNCHANGED).then(|| parse_tier(tier)).flatten();
            let effort = (effort != UNCHANGED && is_effort(&effort.to_lowercase())).then(|| effort.to_lowercase());
            if tier.is_some() || effort.is_some() {
                stages.push(StageAdvice { n, tier, effort, reason: reason.to_string() });
            }
        }
    }
    let verdict = verdict?;
    if verdict == Verdict::Follow {
        stages.clear();
    }
    Some(Advice { verdict, summary, stages })
}

// `#veredito aprovar|corrigir <resumo>` com achados opcionais `#bug`, `#melhoria`/`#improvement` e `#acao`/`#action`.
pub(crate) fn parse_delegation_review(text: &str) -> Option<DelegationReview> {
    let mut verdict = None;
    let mut summary = String::new();
    let mut bugs = Vec::new();
    let mut improvements = Vec::new();
    let mut actions = Vec::new();
    let mut extra_lines = Vec::new();

    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if let Some(rest) = strip_ci_prefix(line, &[MARKER_VERDICT_PT, MARKER_VERDICT_EN]) {
            let (word, tail) = rest.trim().split_once(char::is_whitespace).unwrap_or((rest.trim(), ""));
            if let Some(parsed) = parse_delegation_verdict(word) {
                verdict = Some(parsed);
                summary = tail.trim().to_string();
            }
        } else if let Some(rest) = strip_ci_prefix(line, &[MARKER_BUG]) {
            let item = rest.trim();
            if !item.is_empty() {
                bugs.push(item.to_string());
            }
        } else if let Some(rest) = strip_ci_prefix(line, &[MARKER_IMPROVEMENT_PT, MARKER_IMPROVEMENT_EN]) {
            let item = rest.trim();
            if !item.is_empty() {
                improvements.push(item.to_string());
            }
        } else if let Some(rest) = strip_ci_prefix(line, &[MARKER_ACTION_PT_ACCENT, MARKER_ACTION_PT, MARKER_ACTION_EN]) {
            let item = rest.trim();
            if !item.is_empty() {
                actions.push(item.to_string());
            }
        } else if verdict.is_some() {
            extra_lines.push(line.to_string());
        }
    }

    let verdict = verdict?;
    if verdict == DelegationVerdict::NeedsFix && bugs.is_empty() && improvements.is_empty() && actions.is_empty() && !extra_lines.is_empty() {
        actions.extend(extra_lines);
    }
    Some(DelegationReview {
        verdict,
        summary,
        bugs,
        improvements,
        actions,
    })
}
