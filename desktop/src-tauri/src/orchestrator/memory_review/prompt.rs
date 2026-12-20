use crate::db::{
    ProjectMemory, ReviewMessageEntry,
};

use super::limits::{MAX_MEMORIES_CHARS, MAX_MESSAGES_CHARS, MAX_WORK_STEPS};
use super::redaction::{redact_secrets, truncate_chars, truncate_tail_chars};
use super::skills::LocalSkillSummary;

pub(super) fn is_failure_recovery_block(block: &str) -> bool {
    let lower = block.to_ascii_lowercase();
    let has_failure = lower.contains("failed")
        || lower.contains("falhou")
        || lower.contains("error")
        || lower.contains("erro")
        || block.contains('✗');
    let has_recovery = lower.contains("ok")
        || lower.contains("pass")
        || lower.contains("success")
        || lower.contains("sucesso")
        || block.contains('✓');
    has_failure && has_recovery
}

/// Prioritizes failure -> recovery `[work steps]` blocks up to `MAX_WORK_STEPS` (80).
pub fn prioritize_work_steps(blocks: &[String], max_steps: usize) -> Vec<String> {
    let mut prioritized = Vec::new();
    let mut regular = Vec::new();
    for block in blocks {
        let redacted = redact_secrets(block);
        if is_failure_recovery_block(&redacted) {
            prioritized.push(redacted);
        } else {
            regular.push(redacted);
        }
    }
    prioritized.extend(regular);
    prioritized.truncate(max_steps);
    prioritized
}

pub fn build_review_prompt(
    memories: &[ProjectMemory],
    messages: &[ReviewMessageEntry],
    work_steps: &[String],
    skills: &[LocalSkillSummary],
    card_id: Option<&str>,
    agent: Option<&str>,
) -> String {
    let mem_section = memories_section(memories);
    let msg_section = messages_section(messages);
    let steps_section = work_steps_section(work_steps);
    let skills_section = skills_section(skills);
    let context_meta = format!(
        "card_id: {}, agent: {}",
        card_id.unwrap_or("none"),
        agent.unwrap_or("none")
    );

    format!(
        "Você é o revisor assíncrono de aprendizado do Vokia. Analise o contexto abaixo e retorne APENAS JSON estrito (sem texto fora do JSON).\n\
         Regras:\n\
         1. \"memories\": lista com NO MÁXIMO 3 operações {{\"op\":\"add\"|\"update\"|\"forget\", \"id\":\"opcional para update/forget\", \"fact\":\"texto curto e durável\", \"rationale\":\"motivo\"}}. \
            Proponha APENAS o que for REALMENTE relevante e durável para futuras tarefas (decisões arquiteturais, convenções estáveis do projeto, regras de domínio ou armadilhas recorrentes). \
            Classifique cada fato em \"category\": decision (decisão tomada e o porquê), architecture (estrutura/fluxo do sistema), convention (padrão a seguir), domain (regra de negócio), pitfall (armadilha recorrente), preference (preferência do usuário). \
            NUNCA proponha cadastro ou localização do projeto (nome, pasta, repositório, branch), estado transitório (o que está em andamento, o que acabou de ser criado), caminhos absolutos da máquina, erros pontuais, travas temporárias de ambiente/worktree, fatos óbvios ou qualquer fato que já esteja coberto pelas memórias existentes. \
            NUNCA proponha update ou forget para memórias marcadas como (manual/pinned), e só proponha forget quando uma memória estiver claramente contradita pelo código atual. \
            Sobre planos ou artefatos, o fato só referencia o original (id plano-<card> ou id do artefato, com o título) e orienta a lê-lo com get_artifact(id=...); NUNCA copie o conteúdo (#plano-pronto, #lote, etapas, corpo do artefato).\n\
         2. \"skill\": null OU no máximo 1 objeto {{\"op\":\"create\"|\"update\", \"slug\":\"kebab-case\", \"title\":\"nome\", \"description\":\"descrição\", \"content\":\"conteúdo completo de SKILL.md com frontmatter YAML (name, description)\", \"rationale\":\"motivo\", \"category\":\"decision\"|\"architecture\"|\"convention\"|\"domain\"|\"pitfall\"|\"preference\"}} APENAS quando houver sinal técnico claro (correção recorrente de procedimento, armadilha não óbvia que funcionou, ou skill local incorreta). Nunca crie skill para erros pontuais de ambiente.\n\
         3. Na dúvida ou se não houver aprendizado novo e relevante, retorne {{\"memories\":[],\"skill\":null}}.\n\n\
         Contexto: {context_meta}\n\n\
         === Memórias existentes (<= 12.000 chars) ===\n{mem_section}\n\n\
         === Skills locais ===\n{skills_section}\n\n\
         === Work steps (<= 80, falha->sucesso priorizados) ===\n{steps_section}\n\n\
         === Mensagens recentes (<= 24.000 chars) ===\n{msg_section}\n"
    )
}

fn memories_section(memories: &[ProjectMemory]) -> String {
    let mut buf = String::new();
    for mem in memories {
        let tag = if mem.is_protected() { "manual/pinned" } else { mem.origin_type.as_str() };
        let line = format!("- [{}] ({}) {}\n", mem.id, tag, redact_secrets(&mem.fact));
        if buf.chars().count() + line.chars().count() > MAX_MEMORIES_CHARS {
            break;
        }
        buf.push_str(&line);
    }
    if buf.is_empty() {
        "(nenhuma memória registrada)".to_string()
    } else {
        truncate_chars(&buf, MAX_MEMORIES_CHARS)
    }
}

// Mensagens mais recentes valem mais: o corte descarta o começo.
fn messages_section(messages: &[ReviewMessageEntry]) -> String {
    let mut buf = String::new();
    for msg in messages {
        let card_tag = msg
            .item_id
            .as_deref()
            .filter(|s| !s.is_empty())
            .map(|c| format!(" (card: {c})"))
            .unwrap_or_default();
        buf.push_str(&format!("[{} -> {}{}] {}\n", msg.from_agent, msg.to_agent, card_tag, redact_secrets(&msg.text)));
    }
    if buf.is_empty() {
        "(nenhuma mensagem recente)".to_string()
    } else {
        truncate_tail_chars(&buf, MAX_MESSAGES_CHARS)
    }
}

fn work_steps_section(work_steps: &[String]) -> String {
    let selected = prioritize_work_steps(work_steps, MAX_WORK_STEPS);
    if selected.is_empty() {
        "(nenhum work step recente)".to_string()
    } else {
        selected.join("\n")
    }
}

fn skills_section(skills: &[LocalSkillSummary]) -> String {
    if skills.is_empty() {
        return "(nenhuma skill local instalada)".to_string();
    }
    skills
        .iter()
        .map(|s| format!("- {} ({}): {}", s.slug, s.scope.as_str(), s.preview))
        .collect::<Vec<_>>()
        .join("\n")
}
