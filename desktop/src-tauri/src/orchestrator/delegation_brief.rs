use tauri::{AppHandle, Manager};

use crate::agents::{Agent, Team};
use crate::db::OrchestrationSnapshot;
use crate::plan_proposal::PlanLot;
use crate::orchestration::snapshot::placement_of;
use crate::roles::RoleRegistry;

pub(crate) const WHAT_MAX_CHARS: usize = 200;
pub(crate) const WHY_MAX_CHARS: usize = 400;
pub(crate) const WHERE_MAX_CHARS: usize = 400;
pub(crate) const WHEN_MAX_CHARS: usize = 300;
pub(crate) const TASK_MAX_CHARS: usize = 1200;
pub(crate) const DONE_MAX_CHARS: usize = 400;
pub(crate) const LIMITS_MAX_CHARS: usize = 400;
pub(crate) const RETURNS_MAX_CHARS: usize = 300;
const ROLE_MAX_CHARS: usize = 300;
const ELLIPSIS: char = '…';

const INSTRUCTIONS: &str = "Siga o <pedido_do_usuario> do card ao pé da letra: nomes, números e textos não mudam. Não invente o que falta; pare e reporte a lacuna exata. Faça só a <tarefa>.";
const LIMITS_LABEL: &str = "Limites:";
const WHAT_LABEL: &str = "O quê:";
const WHY_LABEL: &str = "Por quê:";
const WHERE_LABEL: &str = "Onde:";
const WHEN_LABEL: &str = "Quando:";
const DONE_LABEL: &str = "Pronto quando:";
const STEPS_LABEL: &str = "Passos:";
const WHEN_START: &str = "no início";
const WHEN_PREVIOUS: &str = "depois da etapa anterior";
const ITEM_JOINER: &str = "; ";
const NUMBER_JOINER: &str = ", ";
// A linha `@Nome: pedido` do modo texto não diz o retorno: o resultado volta a quem delegou.
const DEFAULT_RETURNS: &str = "Responda a quem delegou com o resultado e o que ficou pendente.";

// Campos que o agente que delega preenche; o app monta as seções, então o formato não depende do modelo.
#[derive(Clone, Debug, Default)]
pub(crate) struct BriefFields {
    pub(crate) what: Option<String>,
    pub(crate) why: Option<String>,
    pub(crate) where_: Option<String>,
    pub(crate) when: Option<String>,
    pub(crate) task: String,
    pub(crate) done: Option<String>,
    pub(crate) limits: Option<String>,
    pub(crate) returns: Option<String>,
}

// Aviso (notify) só exige a tarefa; pedido de trabalho exige também os campos `required`.
struct Rule {
    name: &'static str,
    max: usize,
    required: bool,
    purpose: &'static str,
}

const TASK_RULE: Rule = Rule { name: "task", max: TASK_MAX_CHARS, required: true, purpose: "o que entregar, descrito como resultado" };
const WHAT_RULE: Rule = Rule { name: "what", max: WHAT_MAX_CHARS, required: true, purpose: "uma frase com o que fazer" };
const WHY_RULE: Rule = Rule { name: "why", max: WHY_MAX_CHARS, required: true, purpose: "o objetivo do usuário que a tarefa atende" };
const WHERE_RULE: Rule = Rule { name: "where", max: WHERE_MAX_CHARS, required: false, purpose: "arquivos e pastas" };
const WHEN_RULE: Rule = Rule { name: "when", max: WHEN_MAX_CHARS, required: false, purpose: "do que depende e o que vem depois" };
const DONE_RULE: Rule = Rule { name: "done", max: DONE_MAX_CHARS, required: true, purpose: "como saber que terminou" };
const LIMITS_RULE: Rule = Rule { name: "limits", max: LIMITS_MAX_CHARS, required: false, purpose: "o que não fazer" };
const RETURNS_RULE: Rule = Rule { name: "returns", max: RETURNS_MAX_CHARS, required: true, purpose: "a quem devolver e o que atualizar ou delegar ao terminar" };

impl BriefFields {
    // Texto livre (linha `@Nome:` ou aviso) vira só a tarefa.
    pub(crate) fn from_task(task: &str) -> Self {
        Self {
            task: task.trim().to_string(),
            ..Self::default()
        }
    }

    // Campo longo é recusado, não cortado: o corte silencioso perderia justamente o detalhe que o executor precisa.
    pub(crate) fn validate(&self, notify: bool) -> Result<(), String> {
        check(&TASK_RULE, Some(&self.task))?;
        if notify {
            return Ok(());
        }
        let rules = [
            (&WHAT_RULE, self.what.as_deref()),
            (&WHY_RULE, self.why.as_deref()),
            (&WHERE_RULE, self.where_.as_deref()),
            (&WHEN_RULE, self.when.as_deref()),
            (&DONE_RULE, self.done.as_deref()),
            (&LIMITS_RULE, self.limits.as_deref()),
            (&RETURNS_RULE, self.returns.as_deref()),
        ];
        let mut missing: Vec<&Rule> = Vec::new();
        for (rule, value) in rules {
            if let Err(err) = check(rule, value) {
                if filled(value).is_none() && rule.required {
                    missing.push(rule);
                } else {
                    return Err(err);
                }
            }
        }
        if let Some((first, rest)) = missing.split_first() {
            let mut message = format!(
                "Informe o campo {} da delegação: {}.",
                first.name, first.purpose
            );
            if !rest.is_empty() {
                let others: Vec<&str> = rest.iter().map(|rule| rule.name).collect();
                message.push_str(&format!(
                    " Campos obrigatórios também ausentes: {}.",
                    others.join(", ")
                ));
            }
            return Err(message);
        }
        Ok(())
    }

    pub(crate) fn render(&self, role: &str, kind: Option<&str>, item_id: Option<&str>) -> String {
        let mut sections = vec![format!("<papel>{role}</papel>")];
        let instructions = match filled(self.limits.as_deref()) {
            Some(limits) => format!("{INSTRUCTIONS} {LIMITS_LABEL} {limits}"),
            None => INSTRUCTIONS.to_string(),
        };
        sections.push(format!("<instrucoes>{instructions}</instrucoes>"));
        let four_w: Vec<String> = [
            (WHAT_LABEL, self.what.as_deref()),
            (WHY_LABEL, self.why.as_deref()),
            (WHERE_LABEL, self.where_.as_deref()),
            (WHEN_LABEL, self.when.as_deref()),
        ]
        .into_iter()
        .filter_map(|(label, value)| filled(value).map(|value| format!("{label} {value}")))
        .collect();
        if !four_w.is_empty() {
            sections.push(format!("<4w>\n{}\n</4w>", four_w.join("\n")));
        }
        let mut task = self.task.trim().to_string();
        if let Some(done) = filled(self.done.as_deref()) {
            task.push_str(&format!("\n{DONE_LABEL} {done}"));
        }
        sections.push(format!("<tarefa{}>\n{task}\n</tarefa>", task_attributes(kind, item_id)));
        let returns = filled(self.returns.as_deref()).unwrap_or(DEFAULT_RETURNS);
        sections.push(format!("<retorno>{returns}</retorno>"));
        sections.join("\n")
    }
}

// Etapa liberada pelo fluxo do plano: quem executa lê no card o mesmo 4W e tarefa que a página do plano mostra e edita.
pub(crate) fn stage_brief(lot: &PlanLot) -> String {
    let script = &lot.script;
    let files = script.files.join(NUMBER_JOINER);
    let when = stage_when(lot);
    let four_w: Vec<String> = [
        (WHAT_LABEL, lot.meta.as_str()),
        (WHY_LABEL, script.context.as_str()),
        (WHERE_LABEL, files.as_str()),
        (WHEN_LABEL, when.as_str()),
    ]
    .into_iter()
    .filter_map(|(label, value)| filled(Some(value)).map(|value| format!("{label} {value}")))
    .collect();
    let mut task: Vec<String> = lot.tasks.iter().map(|task| format!("- {task}")).collect();
    if !script.steps.is_empty() {
        task.push(STEPS_LABEL.to_string());
        task.extend(script.steps.iter().enumerate().map(|(index, step)| format!("{}. {step}", index + 1)));
    }
    if !script.done.is_empty() {
        task.push(format!("{DONE_LABEL} {}", script.done.join(ITEM_JOINER)));
    }
    if !script.limits.is_empty() {
        task.push(format!("{LIMITS_LABEL} {}", script.limits.join(ITEM_JOINER)));
    }
    let mut sections = vec![format!("<4w>\n{}\n</4w>", four_w.join("\n"))];
    if !task.is_empty() {
        sections.push(format!("<tarefa>\n{}\n</tarefa>", task.join("\n")));
    }
    sections.join("\n")
}

// Sem `apos:` a etapa espera a anterior; `apos:0` (lista vazia) começa junto da primeira.
fn stage_when(lot: &PlanLot) -> String {
    match lot.after.as_deref() {
        _ if lot.n == 1 => WHEN_START.to_string(),
        Some([]) => WHEN_START.to_string(),
        None => WHEN_PREVIOUS.to_string(),
        Some([single]) => format!("depois da etapa {single}"),
        Some(stages) => {
            let numbers: Vec<String> = stages.iter().map(u32::to_string).collect();
            format!("depois das etapas {}", numbers.join(NUMBER_JOINER))
        }
    }
}

fn check(rule: &Rule, value: Option<&str>) -> Result<(), String> {
    let Some(value) = filled(value) else {
        if rule.required {
            return Err(format!(
                "Informe o campo {} da delegação: {}.",
                rule.name, rule.purpose
            ));
        }
        return Ok(());
    };
    let length = value.chars().count();
    if length > rule.max {
        return Err(format!(
            "O campo {} passa de {} caracteres ({length}). Encurte: descreva o resultado esperado, sem colar código, diffs nem números de linha.",
            rule.name, rule.max
        ));
    }
    Ok(())
}

fn filled(value: Option<&str>) -> Option<&str> {
    value.map(str::trim).filter(|value| !value.is_empty())
}

pub(crate) const PLANNING_KIND: &str = "planejar";

pub(crate) fn is_brief_of_kind(request: &str, kind: &str) -> bool {
    request.contains(&format!("<tarefa{}", task_attributes(Some(kind), None)))
}

// Ao retomar uma sessão já ativa, o agente já conhece seu papel e as instruções fixas do brief.
// Remove `<papel>` e a parte fixa de `<instrucoes>`, mantendo limites da tarefa, `<4w>`, `<tarefa>` e `<retorno>`.
pub(crate) fn strip_resume_redundant_sections(text: &str) -> String {
    if !text.contains("<papel>") && !text.contains("<instrucoes>") {
        return text.to_string();
    }
    let mut out = strip_tag_block(text, "<papel>", "</papel>");
    if let Some((start, end, inner)) = find_tag_block(&out, "<instrucoes>", "</instrucoes>") {
        let trimmed = inner.trim();
        let replacement = if let Some(rest) = trimmed.strip_prefix(INSTRUCTIONS) {
            let rest = rest.trim();
            if let Some(limits) = rest.strip_prefix(LIMITS_LABEL) {
                let limits = limits.trim();
                if limits.is_empty() {
                    String::new()
                } else {
                    format!("<limites>{limits}</limites>")
                }
            } else if rest.is_empty() {
                String::new()
            } else {
                format!("<instrucoes>{rest}</instrucoes>")
            }
        } else {
            out[start..end].to_string()
        };
        let mut rebuilt = String::with_capacity(out.len());
        rebuilt.push_str(&out[..start]);
        if !replacement.is_empty() {
            rebuilt.push_str(&replacement);
            rebuilt.push_str(&out[end..]);
        } else {
            let after = out[end..].strip_prefix('\n').unwrap_or(&out[end..]);
            rebuilt.push_str(after);
        }
        out = rebuilt;
    }
    out.trim().to_string()
}

fn find_tag_block<'a>(text: &'a str, open: &str, close: &str) -> Option<(usize, usize, &'a str)> {
    let start = text.find(open)?;
    let inner_start = start + open.len();
    let rel_end = text[inner_start..].find(close)?;
    let inner_end = inner_start + rel_end;
    let end = inner_end + close.len();
    Some((start, end, &text[inner_start..inner_end]))
}

fn strip_tag_block(text: &str, open: &str, close: &str) -> String {
    let Some((start, end, _)) = find_tag_block(text, open, close) else {
        return text.to_string();
    };
    let after = text[end..].strip_prefix('\n').unwrap_or(&text[end..]);
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..start]);
    out.push_str(after);
    out
}

fn task_attributes(kind: Option<&str>, item_id: Option<&str>) -> String {
    let mut attributes = String::new();
    if let Some(kind) = filled(kind) {
        attributes.push_str(&format!(" tipo=\"{kind}\""));
    }
    if let Some(item_id) = filled(item_id) {
        attributes.push_str(&format!(" card=\"{item_id}\""));
    }
    attributes
}

// Quem recebe já tem o papel completo no prompt de sistema; aqui vai só o lembrete curto de quem ele é no flow.
pub(crate) fn role_summary(
    app: &AppHandle,
    team: &Team,
    snapshot: Option<&OrchestrationSnapshot>,
    agent: &Agent,
) -> String {
    let name = team.name_of(agent);
    let Some(profile) = team.profile(agent) else {
        return format!("Você é {name}.");
    };
    let layer = snapshot.and_then(|snapshot| {
        let placement = placement_of(snapshot, agent)?;
        snapshot
            .layers
            .iter()
            .find(|layer| layer.id == placement.layer_id)
            .map(|layer| layer.name.clone())
    });
    // O resumo é só lembrete: papel ilegível no registro não impede a delegação, que segue sem a descrição.
    let description = app
        .state::<RoleRegistry>()
        .of_profile(profile)
        .ok()
        .flatten()
        .map(|role| role.description.trim().to_string())
        .filter(|description| !description.is_empty());
    let mut summary = format!("Você é {name}, {}", profile.role);
    if let Some(layer) = layer {
        summary.push_str(&format!(" (camada {layer})"));
    }
    if let Some(description) = description {
        summary.push_str(&format!(": {description}"));
    }
    truncated(&summary, ROLE_MAX_CHARS)
}

fn truncated(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
    cut.push(ELLIPSIS);
    cut
}

#[cfg(test)]
#[path = "../../tests/delegation_brief_tests.rs"]
mod tests;
