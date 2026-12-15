use super::*;

#[test]
fn vague_prompt_scores_low_and_gives_suggestions() {
    let res = evaluate_prompt("arruma isso");
    assert!(res.score <= 1);
    assert!(!res.suggestions.is_empty());
}

#[test]
fn clear_prompt_scores_high() {
    let res = evaluate_prompt(
        "Corrigir o filtro de mensagens em desktop/src/features/team/timeline.ts e garantir que npm run typecheck passe sem erros.",
    );
    assert_eq!(res.score, 4);
    assert!(res.issues.is_empty());
}

#[test]
fn complete_plan_scores_max() {
    let plan = "## Objetivo\nCorrigir bug.\n1. Editar src/main.rs\nVerificação: rodar cargo test.";
    let res = evaluate_plan(plan);
    assert_eq!(res.score, 4);
}

#[test]
fn delegation_rejects_empty_and_accepts_actionable() {
    assert!(!evaluate_delegation("faz aí").value);
    assert!(
        evaluate_delegation(
            "Implementar compactação em desktop/src-tauri/src/attachments/mod.rs e validar com cargo test."
        )
        .value
    );
}

#[test]
fn i18n_en_us_issues_suggestions_and_reasons() {
    let prompt_en = evaluate_prompt_with_locale("fix it", Locale::EnUs);
    assert!(prompt_en.issues.iter().any(|i| i.contains("too short")));
    assert!(prompt_en.suggestions.iter().any(|s| s.contains("minimum context")));

    let plan_en = evaluate_plan_with_locale("just do it", Locale::EnUs);
    assert!(plan_en.issues.iter().any(|i| i.contains("clear goal")));

    let del_en = evaluate_delegation_with_locale(
        "Implement compaction in desktop/src-tauri/src/attachments/mod.rs and verify with cargo test.",
        Locale::EnUs,
    );
    assert!(del_en.value);
    assert_eq!(
        del_en.reasons,
        vec!["Delegation contains a goal and minimum context.".to_string()]
    );
}

#[test]
fn auto_routing_picks_matching_agent_and_learns_from_feedback() {
    let candidates = vec![
        RoutingCandidate {
            id: "Lumen".to_string(),
            name: "Lumen".to_string(),
            role: "Frontend Developer Vue CSS UI".to_string(),
            instructions: "Componentes visuais e estilização".to_string(),
        },
        RoutingCandidate {
            id: "Flint".to_string(),
            name: "Flint".to_string(),
            role: "Backend Developer Rust SQLite API".to_string(),
            instructions: "Consultas SQL e comandos Tauri".to_string(),
        },
    ];
    let picked = route_message("Ajustar layout CSS do componente Vue", &candidates);
    assert_eq!(picked.agent_id.as_deref(), Some("Lumen"));
    assert!(picked.confidence > 0.4);

    // Feedback incremental reforça um termo novo ("migration") para qualquer agente.
    record_routing_outcome("Executar migration v12 no banco", "Flint", true);
    record_routing_outcome("Executar migration v12 no banco", "Flint", true);
    let learned = route_message("Criar migration v13", &candidates);
    assert_eq!(learned.agent_id.as_deref(), Some("Flint"));
}
