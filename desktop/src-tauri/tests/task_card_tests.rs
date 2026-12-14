use super::*;

fn execution(outcome: Option<&str>, pause_requested: bool) -> TaskExecution {
    TaskExecution {
        id: 1,
        project_id: 1,
        item_id: "1".to_string(),
        started_at: 0,
        ended_at: outcome.map(|_| 10),
        outcome: outcome.map(str::to_string),
        pause_requested,
        error: None,
    }
}

fn decision(resolved: bool) -> StoredDecision {
    StoredDecision {
        id: 1,
        project_id: 1,
        item_id: Some("plano-1.1".to_string()),
        agent: "axiom".to_string(),
        kind: "revisao".to_string(),
        title: "Roteiro".to_string(),
        detail: String::new(),
        options: Vec::new(),
        request: String::new(),
        channel_id: None,
        created_at: 1,
        resolved_at: resolved.then_some(2),
        answer: resolved.then(|| "Aprovar".to_string()),
        questions: Vec::new(),
    }
}

fn working() -> LiveWork {
    LiveWork {
        active: vec![TaskCardAgent {
            agent: Agent::from_stored("axiom").expect("agente conhecido"),
            item_id: "1".to_string(),
            state: AgentState::Thinking,
        }],
        queued: false,
    }
}

fn idle(queued: bool) -> LiveWork {
    LiveWork { active: Vec::new(), queued }
}

#[test]
fn execucao_encerrada_mostra_o_resultado_mesmo_com_decisao_ou_agente_sobrando() {
    let open = [decision(false)];
    assert_eq!(phase_of(&execution(Some("concluida"), false), None, &open, &working()), TaskPhase::Concluida);
    assert_eq!(phase_of(&execution(Some("falhou"), false), None, &[], &idle(false)), TaskPhase::Falhou);
    assert_eq!(phase_of(&execution(Some("parada"), true), None, &[], &working()), TaskPhase::Parada);
}

#[test]
fn decisao_aberta_vence_pausa_e_trabalho_em_andamento() {
    let open = [decision(false)];
    assert_eq!(phase_of(&execution(None, true), None, &open, &working()), TaskPhase::AguardandoVoce);
    let answered = [decision(true)];
    assert_eq!(phase_of(&execution(None, false), None, &answered, &working()), TaskPhase::Executando);
}

#[test]
fn pausa_pedida_espera_o_turno_atual_terminar() {
    assert_eq!(phase_of(&execution(None, true), None, &[], &working()), TaskPhase::Pausando);
    assert_eq!(phase_of(&execution(None, true), None, &[], &idle(true)), TaskPhase::Pausada);
}

#[test]
fn sem_agente_rodando_o_card_em_revisao_ou_na_fila_aparece_assim() {
    assert_eq!(phase_of(&execution(None, false), Some("In review"), &[], &idle(false)), TaskPhase::Revisao);
    assert_eq!(phase_of(&execution(None, false), Some("In progress"), &[], &idle(true)), TaskPhase::Fila);
    assert_eq!(phase_of(&execution(None, false), Some("In review"), &[], &working()), TaskPhase::Executando);
}
