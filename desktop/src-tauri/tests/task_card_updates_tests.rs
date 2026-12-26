// Formas de falha: turno que começa e termina reenviar o card; consentimento virar pergunta; card em revisão com
// etapa pendente anunciar entrega; resposta do agente na revisão reabrir a execução na conversa.
use super::*;
use crate::agents::Agent;
use crate::db::{StoredDecision, TaskExecution};
use crate::events::AgentState;
use crate::orchestrator::task_card::{TaskCardAgent, TaskCardFace, TaskPhase};

fn stage(id: &str, column: &str) -> TaskCardStage {
    TaskCardStage {
        id: id.to_string(),
        title: id.to_string(),
        who: "argo".to_string(),
        column: Some(column.to_string()),
        state: None,
        review_gate: false,
    }
}

fn card(column: &str) -> TaskCardSnapshot {
    TaskCardSnapshot {
        execution: TaskExecution {
            id: 1,
            project_id: 1,
            item_id: "T1".to_string(),
            started_at: 0,
            ended_at: None,
            outcome: None,
            pause_requested: false,
            error: None,
        },
        face: TaskCardFace {
            phase: TaskPhase::Executando,
            title: "Vídeo".to_string(),
            criteria_done: 0,
            criteria_total: 0,
            criteria: Vec::new(),
            stages: Vec::new(),
        },
        column: Some(column.to_string()),
        active: Vec::new(),
        decisions: Vec::new(),
        artifacts: Vec::new(),
        milestones: Vec::new(),
        updates: Vec::new(),
    }
}

fn working(mut card: TaskCardSnapshot) -> TaskCardSnapshot {
    card.active.push(TaskCardAgent {
        agent: Agent::from_stored("argo").expect("agente conhecido"),
        item_id: "T1".to_string(),
        state: AgentState::Thinking,
    });
    card
}

fn asking(mut card: TaskCardSnapshot, kind: &str) -> TaskCardSnapshot {
    card.decisions.push(StoredDecision {
        id: 1,
        project_id: 1,
        item_id: Some("T1".to_string()),
        agent: "argo".to_string(),
        kind: kind.to_string(),
        title: "Tom".to_string(),
        detail: String::new(),
        options: Vec::new(),
        request: String::new(),
        channel_id: None,
        created_at: 1,
        resolved_at: None,
        answer: None,
        questions: Vec::new(),
    });
    card
}

#[test]
fn turno_e_consentimento_nao_mudam_o_momento_mas_pergunta_muda() {
    assert_eq!(moment_of(&card("In progress")), TaskCardMoment::Andamento);
    assert_eq!(moment_of(&working(card("In progress"))), TaskCardMoment::Andamento);
    assert_eq!(moment_of(&asking(card("In progress"), "consentimento")), TaskCardMoment::Andamento);
    assert_eq!(moment_of(&asking(card("In progress"), "escolha")), TaskCardMoment::Pergunta);
}

#[test]
fn pausa_so_e_anunciada_quando_o_turno_atual_termina() {
    let mut paused = card("In progress");
    paused.execution.pause_requested = true;
    assert_eq!(moment_of(&paused), TaskCardMoment::Pausada);
    assert_eq!(moment_of(&working(paused)), TaskCardMoment::Andamento);
}

#[test]
fn revisao_exige_todas_as_etapas_prontas_e_sobrevive_a_conversa_e_validacao() {
    let mut review = card("In review");
    review.face.stages = vec![stage("T1.1", "In review"), stage("T1.2", "Ready")];
    assert_eq!(moment_of(&review), TaskCardMoment::Andamento);
    review.face.stages[1].column = Some("Done".to_string());
    assert_eq!(moment_of(&review), TaskCardMoment::Revisao);
    assert_eq!(moment_of(&asking(working(review), "validacao")), TaskCardMoment::Revisao);
}

#[test]
fn execucao_encerrada_anuncia_o_resultado_mesmo_com_pergunta_aberta() {
    for (outcome, moment) in [
        (OUTCOME_DONE, TaskCardMoment::Concluida),
        (OUTCOME_FAILED, TaskCardMoment::Falhou),
        ("parada", TaskCardMoment::Parada),
    ] {
        let mut ended = asking(card("Ready"), "pergunta");
        ended.execution.outcome = Some(outcome.to_string());
        assert_eq!(moment_of(&ended), moment);
    }
}
