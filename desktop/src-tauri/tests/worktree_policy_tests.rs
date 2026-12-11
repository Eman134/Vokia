use super::*;

const CARD: Option<&str> = Some("card-1");
const NO_CARD: Option<&str> = None;

fn context(
    has_existing_worktree: bool,
    project_in_use: bool,
    parallel_intent: bool,
) -> WorktreeContext {
    WorktreeContext {
        has_existing_worktree,
        project_in_use,
        parallel_intent,
    }
}

#[test]
fn sempre_usa_worktree_em_pedido_com_card_independentemente_do_contexto() {
    let contexts = [
        context(false, false, false),
        context(true, false, false),
        context(false, true, false),
        context(false, false, true),
        context(true, true, true),
    ];
    for ctx in contexts {
        assert!(should_use("sempre", &ctx, CARD), "{ctx:?}");
    }
}

#[test]
fn paralelo_nao_usa_worktree_em_task_sequencial_isolada() {
    assert!(!should_use(
        "paralelo",
        &context(false, false, false),
        CARD
    ));
}

#[test]
fn paralelo_usa_worktree_quando_ha_reuso_projeto_em_uso_ou_paralelismo() {
    let cases = [
        context(true, false, false),
        context(false, true, false),
        context(false, false, true),
        context(true, true, true),
    ];
    for ctx in cases {
        assert!(should_use("paralelo", &ctx, CARD), "{ctx:?}");
    }
}

#[test]
fn nunca_nao_usa_worktree_mesmo_com_card_e_contexto_ativo() {
    let contexts = [
        context(false, false, false),
        context(true, true, true),
    ];
    for ctx in contexts {
        assert!(!should_use("nunca", &ctx, CARD), "{ctx:?}");
    }
}

#[test]
fn pedido_sem_card_nunca_usa_worktree_em_nenhuma_politica() {
    for policy in ["sempre", "paralelo", "nunca"] {
        for ctx in [context(false, false, false), context(true, true, true)] {
            assert!(!should_use(policy, &ctx, NO_CARD), "{policy} {ctx:?}");
        }
    }
}

#[test]
fn plan_has_parallel_stages_identifica_etapas_sequenciais_e_paralelas() {
    assert!(!plan_has_parallel_stages(&[]));
    assert!(!plan_has_parallel_stages(&[(1, vec![])]));
    assert!(!plan_has_parallel_stages(&[
        (1, vec![]),
        (2, vec![1]),
        (3, vec![2]),
    ]));
    assert!(plan_has_parallel_stages(&[(1, vec![]), (2, vec![])]));
    assert!(plan_has_parallel_stages(&[
        (1, vec![]),
        (2, vec![1]),
        (3, vec![1]),
    ]));
    assert!(plan_has_parallel_stages(&[
        (1, vec![]),
        (2, vec![]),
        (3, vec![1, 2]),
        (4, vec![2, 1, 1]),
    ]));
}

#[test]
fn card_marcado_como_worktree_usa_worktree_mesmo_com_politica_nunca() {
    let policy = policy_for_card(Some(WORKSPACE_WORKTREE), "nunca");
    assert!(should_use(policy, &context(false, false, false), CARD));
}

#[test]
fn card_marcado_como_local_roda_na_pasta_do_projeto_mesmo_com_politica_sempre() {
    let policy = policy_for_card(Some(WORKSPACE_LOCAL), "sempre");
    assert!(!should_use(policy, &context(true, true, true), CARD));
}

#[test]
fn card_sem_escolha_segue_a_politica_do_mapa() {
    assert_eq!(policy_for_card(None, "paralelo"), "paralelo");
    assert_eq!(policy_for_card(Some("desconhecido"), "sempre"), "sempre");
}
