use super::{answers_without_motive, limit_decision, parallel_definition};
use crate::agents::Agent;
use crate::events::DecisionKind;
use crate::orchestration::policy;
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
