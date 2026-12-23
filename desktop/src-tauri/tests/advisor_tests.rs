use crate::claude::{ToolActivity, ToolCategory, ToolStatus, TurnActivity};
use crate::i18n::Locale;
use crate::plan_proposal::PlanLot;
use crate::providers::ModelTier;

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
        PlanLot { n: 1, who: Some("lumen".to_string()), ..PlanLot::default() },
        PlanLot { n: 2, who: None, ..PlanLot::default() },
        PlanLot { n: 3, who: Some("ember".to_string()), ..PlanLot::default() },
    ];
    let parsed = advice("#veredito escalar\n#etapa 1|advanced|high|a\n#etapa 2|advanced|high|b\n#etapa 3|advanced|high|c").unwrap();
    let picks = picks_for(&parsed, &lots);
    assert_eq!(picks.len(), 1);
    assert_eq!(picks[0].agent, "lumen");
}

#[test]
fn delegation_review_parses_approval_in_pt_and_en() {
    let pt = parse_delegation_review("#veredito aprovar entrega completa e validada").unwrap();
    assert_eq!(pt.verdict, DelegationVerdict::Approve);
    assert_eq!(pt.summary, "entrega completa e validada");

    let en = parse_delegation_review("#verdict approve all requirements met").unwrap();
    assert_eq!(en.verdict, DelegationVerdict::Approve);
    assert_eq!(en.summary, "all requirements met");
}

#[test]
fn delegation_review_parses_bugs_improvements_and_actions() {
    let raw = "\
#veredito corrigir Falta tratar erro de rede e o teste falhou
#bug Retorno 500 causa panic no unwrap
#melhoria Extrair validação para helper puro
#ação Substituir unwrap por Result e rodar cargo test";
    let parsed = parse_delegation_review(raw).unwrap();
    assert_eq!(parsed.verdict, DelegationVerdict::NeedsFix);
    assert_eq!(parsed.bugs, vec!["Retorno 500 causa panic no unwrap"]);
    assert_eq!(parsed.improvements, vec!["Extrair validação para helper puro"]);
    assert_eq!(parsed.actions, vec!["Substituir unwrap por Result e rodar cargo test"]);

    let pt_feedback = parsed.formatted_feedback(Locale::PtBr);
    assert!(pt_feedback.contains("Bugs / problemas encontrados:"));
    assert!(pt_feedback.contains("Retorno 500 causa panic no unwrap"));

    let en_feedback = parsed.formatted_feedback(Locale::EnUs);
    assert!(en_feedback.contains("Bugs / issues found:"));
    assert!(en_feedback.contains("Important improvements:"));
}

#[test]
fn delegation_review_falls_back_to_plain_lines_when_needs_fix_has_no_finding_markers() {
    let raw = "#veredito corrigir Incompleto\nFaltou atualizar o schema MCP.\nFaltou teste unitário.";
    let parsed = parse_delegation_review(raw).unwrap();
    assert_eq!(parsed.verdict, DelegationVerdict::NeedsFix);
    assert_eq!(parsed.actions.len(), 2);
}

#[test]
fn summarize_activity_highlights_edits_and_failed_commands() {
    let activity = TurnActivity {
        tools: vec![
            ToolActivity {
                call_id: "1".to_string(),
                name: "edit_file".to_string(),
                category: ToolCategory::Edit,
                target: "src/app.rs".to_string(),
                status: ToolStatus::Ok,
                description: None,
                added: Some(12),
                removed: Some(3),
                change: None,
                duration_ms: None,
                detail: None,
                result: None,
                exit_code: None,
                args: None,
            },
            ToolActivity {
                call_id: "2".to_string(),
                name: "cargo test".to_string(),
                category: ToolCategory::Command,
                target: "cargo test".to_string(),
                status: ToolStatus::Failed,
                description: None,
                added: None,
                removed: None,
                change: None,
                duration_ms: None,
                detail: None,
                result: Some("test failed: assertion_eq".to_string()),
                exit_code: Some(101),
                args: None,
            },
        ],
        ..TurnActivity::default()
    };
    let summary = summarize_activity(Some(&activity)).unwrap();
    assert!(summary.contains("[edit:ok] edit_file (src/app.rs) +12/-3"), "{summary}");
    assert!(summary.contains("[cmd:FAILED] cargo test (cargo test) exit=101 => test failed: assertion_eq"), "{summary}");
}

#[test]
fn revision_prompt_carries_requester_round_and_feedback() {
    let prompt = build_revision_prompt(Locale::PtBr, "Argo", "Corrigir bug X", 1, 2);
    assert!(prompt.contains("Argo"));
    assert!(prompt.contains("1/2"));
    assert!(prompt.contains("Corrigir bug X"));
}
