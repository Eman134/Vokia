use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use crate::agents::Agent;
use crate::events::DecisionKind;
use crate::orchestrator::decision_dedup::{reconcile_open_decision, DecisionOpenAction};
use crate::orchestrator::ephemeral_runtime::lock_ephemeral_room;
use crate::state::PendingDecision;

use super::{next_ephemeral_decision_id, room_decisions_to_close, split_marked_decision};

fn pending(
    room_id: Option<&str>,
    kind: DecisionKind,
    title: &str,
    options: &[&str],
) -> PendingDecision {
    PendingDecision {
        agent: Agent::ember(),
        project_id: 1,
        kind,
        title: title.to_string(),
        detail: String::new(),
        request: "pedido".to_string(),
        item_id: None,
        options: options.iter().map(|opt| opt.to_string()).collect(),
        questions: Vec::new(),
        channel_id: None,
        room_id: room_id.map(str::to_string),
    }
}

#[test]
fn linha_decisao_vira_cartao_e_sai_do_texto() {
    let reply = "Escolha abaixo.\n\n#decisao escolha|Moeda|Qual usar?|Real (BRL);Dólar (USD)".to_string();
    let (text, decision) = split_marked_decision(reply);
    assert_eq!(text, "Escolha abaixo.");
    let decision = decision.expect("cartão");
    assert_eq!(decision.title, "Moeda");
    assert_eq!(decision.options, ["Real (BRL)", "Dólar (USD)"]);
}

#[test]
fn so_a_linha_decisao_deixa_o_titulo_como_mensagem() {
    let (text, decision) = split_marked_decision("#decisao escolha|Moeda|Qual usar?|Real;Dólar".to_string());
    assert_eq!(text, "Moeda");
    assert!(decision.is_some());
}

#[test]
fn linha_malformada_continua_visivel() {
    let reply = "#decisao inexistente|Moeda||".to_string();
    let (text, decision) = split_marked_decision(reply.clone());
    assert_eq!(text, reply);
    assert!(decision.is_none());
}

#[test]
fn decisoes_equivalentes_no_mesmo_escopo_sao_deduplicadas() {
    let mut open = HashMap::new();
    let first = pending(Some("room-1"), DecisionKind::Escolha, "Integrar card T1?", &["Trazer para a develop", "Descartar"]);
    open.insert(10, first);

    let same_title = pending(Some("room-1"), DecisionKind::Escolha, "  integrar card t1  ", &["Outra opção"]);
    assert!(matches!(reconcile_open_decision(&mut open, same_title), DecisionOpenAction::Duplicate(10)));

    let same_options = pending(Some("room-1"), DecisionKind::Escolha, "O que fazer com o worktree?", &["Descartar", "Trazer para a develop"]);
    assert!(matches!(reconcile_open_decision(&mut open, same_options), DecisionOpenAction::Duplicate(10)));
    assert_eq!(open.len(), 1);
}

#[test]
fn decisoes_distintas_compativeis_no_mesmo_escopo_sao_agrupadas_em_multiple_decisions() {
    let mut open = HashMap::new();
    let first = pending(Some("room-1"), DecisionKind::Escolha, "Integrar card T1?", &["Trazer para a develop", "Descartar"]);
    open.insert(10, first);

    let second = pending(Some("room-1"), DecisionKind::Escolha, "Rodar E2E antes do merge?", &["Sim", "Não"]);
    match reconcile_open_decision(&mut open, second) {
        DecisionOpenAction::Merged(id, merged) => {
            assert_eq!(id, 10);
            assert_eq!(merged.kind, DecisionKind::Pergunta);
            assert!(merged.options.is_empty());
            assert_eq!(merged.questions.len(), 2);
            assert_eq!(merged.questions[0].title, "Integrar card T1?");
            assert_eq!(merged.questions[1].title, "Rodar E2E antes do merge?");
        }
        _ => panic!("deveria agrupar em multiple decisions (questions)"),
    }

    // Reenviar qualquer uma das perguntas já agrupadas deve deduplicar sem duplicar a rodada.
    let repeat = pending(Some("room-1"), DecisionKind::Escolha, "Rodar E2E antes do merge?", &["Sim", "Não"]);
    assert!(matches!(reconcile_open_decision(&mut open, repeat), DecisionOpenAction::Duplicate(10)));
}

#[test]
fn decisoes_de_escopos_ou_tipos_especiais_nao_sao_mescladas() {
    let mut open = HashMap::new();
    open.insert(10, pending(Some("room-1"), DecisionKind::Escolha, "Pergunta 1", &["A", "B"]));

    let other_room = pending(Some("room-2"), DecisionKind::Escolha, "Pergunta 2", &["C", "D"]);
    assert!(matches!(reconcile_open_decision(&mut open, other_room), DecisionOpenAction::Create(_)));

    let consent = pending(Some("room-1"), DecisionKind::Consentimento, "Confirmar comando?", &["Confirmar", "Cancelar"]);
    assert!(matches!(reconcile_open_decision(&mut open, consent), DecisionOpenAction::Create(_)));
}

#[tokio::test]
async fn lock_por_thread_efemera_serializa_execucoes_concorrentes() {
    let active = Arc::new(AtomicUsize::new(0));
    let max_seen = Arc::new(AtomicUsize::new(0));

    let run = |active: Arc<AtomicUsize>, max_seen: Arc<AtomicUsize>| async move {
        let _guard = lock_ephemeral_room("room-serial-test").await;
        let now = active.fetch_add(1, Ordering::SeqCst) + 1;
        max_seen.fetch_max(now, Ordering::SeqCst);
        tokio::time::sleep(Duration::from_millis(40)).await;
        active.fetch_sub(1, Ordering::SeqCst);
    };

    tokio::join!(run(active.clone(), max_seen.clone()), run(active.clone(), max_seen.clone()));
    assert_eq!(max_seen.load(Ordering::SeqCst), 1, "nunca pode haver 2 instâncias simultâneas na mesma thread");
}

#[test]
fn ids_de_decisao_efemera_sao_unicos_e_seguros_para_js() {
    let first = next_ephemeral_decision_id();
    let second = next_ephemeral_decision_id();
    assert!(first >= 1_000_000_000_000);
    assert_eq!(second, first + 1);
    assert!(second < 9_007_199_254_740_991, "deve caber em Number.MAX_SAFE_INTEGER");
}

#[test]
fn mensagem_do_usuario_na_thread_fecha_apenas_decisoes_conversacionais_daquela_thread() {
    let mut open = HashMap::new();
    open.insert(1, pending(Some("room-a"), DecisionKind::Aprovacao, "Aprovar commit?", &["Aprovar"]));
    open.insert(2, pending(Some("room-b"), DecisionKind::Aprovacao, "Aprovar commit?", &["Aprovar"]));
    open.insert(3, pending(Some("room-a"), DecisionKind::Consentimento, "Confirmar?", &["Confirmar"]));
    let mut switch = pending(Some("room-a"), DecisionKind::Escolha, "Trocar provedor?", &["Gemini"]);
    switch.request = "provider-switch:{}".to_string();
    open.insert(4, switch);
    open.insert(5, pending(Some("room-a"), DecisionKind::Plano, "Aprovar plano", &["Aprovar"]));

    let to_close = room_decisions_to_close(&open, "room-a");
    assert_eq!(to_close, vec![1], "só a aprovação antiga da room-a deve fechar");
}

#[test]
fn resposta_com_room_id_divergente_e_recusada() {
    use crate::orchestrator::flow::matches_expected_room;
    assert!(matches_expected_room(Some("room-a"), Some("room-a")));
    assert!(!matches_expected_room(Some("room-a"), Some("room-b")));
    assert!(!matches_expected_room(None, Some("room-a")));
    assert!(matches_expected_room(Some("room-a"), None));
    assert!(matches_expected_room(None, None));
}
