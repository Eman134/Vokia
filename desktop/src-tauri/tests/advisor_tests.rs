use super::*;

const STAGES: [u32; 3] = [1, 2, 3];

fn advice(text: &str) -> Option<Advice> {
    parse_advice(text, &STAGES)
}

#[test]
fn well_formed_reply_is_read() {
    let parsed = advice("#veredito escalar etapa 2 mexe no banco\n#etapa 2|advanced|high|migração\n#etapa 1|-|low|texto").unwrap();
    assert_eq!(parsed.verdict, Verdict::Escalate);
    assert_eq!(parsed.summary, "etapa 2 mexe no banco");
    assert_eq!(parsed.stages.len(), 2);
    assert_eq!((parsed.stages[0].tier, parsed.stages[0].effort.as_deref()), (Some(ModelTier::Advanced), Some("high")));
    assert_eq!((parsed.stages[1].tier, parsed.stages[1].effort.as_deref()), (None, Some("low")));
}

#[test]
fn reply_without_a_verdict_is_not_advice() {
    assert_eq!(advice(""), None);
    assert_eq!(advice("Acho que a etapa 2 precisa de um modelo melhor."), None);
    assert_eq!(advice("#veredito talvez\n#etapa 1|advanced|high|x"), None);
}

#[test]
fn follow_drops_any_stage_lines() {
    let parsed = advice("#veredito seguir tudo certo\n#etapa 1|advanced|max|x").unwrap();
    assert_eq!(parsed.verdict, Verdict::Follow);
    assert!(parsed.stages.is_empty());
}

#[test]
fn invalid_values_are_dropped_not_guessed() {
    let parsed = advice("#veredito ajustar\n#etapa 1|gigante|extremo|x\n#etapa 2|advanced|extremo|y\n#etapa 3|turbo|high|z").unwrap();
    assert_eq!(parsed.stages.len(), 2);
    assert_eq!((parsed.stages[0].n, parsed.stages[0].tier, parsed.stages[0].effort.clone()), (2, Some(ModelTier::Advanced), None));
    assert_eq!((parsed.stages[1].n, parsed.stages[1].tier, parsed.stages[1].effort.as_deref()), (3, None, Some("high")));
}

#[test]
fn unknown_duplicate_and_malformed_stage_lines_are_ignored() {
    let parsed = advice("#veredito ajustar\n#etapa 9|advanced|high|x\n#etapa dois|advanced|high|x\n#etapa 1|advanced\n#etapa 1|advanced|high|a\n#etapa 1|basic|low|b\n#etapa 1|-|-|nada").unwrap();
    assert_eq!(parsed.stages.len(), 1);
    assert_eq!(parsed.stages[0].reason, "a");
}

#[test]
fn stage_without_change_is_dropped() {
    let parsed = advice("#veredito ajustar\n#etapa 1|-|-|nada a mudar").unwrap();
    assert!(parsed.stages.is_empty());
}

#[test]
fn markers_survive_surrounding_prose_and_case() {
    let parsed = advice("Segue o parecer:\n  #veredito Escalar ok\n  #etapa 3|Advanced|HIGH|risco\nobrigado").unwrap();
    assert_eq!(parsed.stages[0].tier, Some(ModelTier::Advanced));
    assert_eq!(parsed.stages[0].effort.as_deref(), Some("high"));
}

#[test]
fn picks_need_a_known_executor_outside_the_orchestrator() {
    let lots = vec![
        PlanLot { n: 1, who: Some("Lumen".to_string()), ..PlanLot::default() },
        PlanLot { n: 2, who: None, ..PlanLot::default() },
        PlanLot { n: 3, who: Some("ember".to_string()), ..PlanLot::default() },
    ];
    let parsed = advice("#veredito escalar\n#etapa 1|advanced|high|a\n#etapa 2|advanced|high|b\n#etapa 3|advanced|high|c").unwrap();
    let picks = picks_for(&parsed, &lots);
    assert_eq!(picks.len(), 1);
    assert_eq!(picks[0].agent, "Lumen");
}
