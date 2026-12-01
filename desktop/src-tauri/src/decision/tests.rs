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
