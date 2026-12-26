// Falhas cobertas: verificador parando a tarefa por "falta" de algo que o agente gravou por ferramenta sem citar no
// texto; evidência crescendo sem limite numa tarefa longa; turno sem ferramenta apagando a evidência anterior.
use crate::task::{TaskDefinition, TaskKind};

use super::{verifier_message, GoalTracker};

fn message(goal: &GoalTracker) -> String {
    let definition = TaskDefinition {
        kind: TaskKind::Demanda,
        nova_tarefa: true,
        objetivo: "planejar o card".to_string(),
        criterion: "plano salvo".to_string(),
        verify: true,
        participants: Vec::new(),
        alternate: false,
        variables: Vec::new(),
        stop: None,
    };
    verifier_message(&definition, &["Argo: pronto".to_string()], "", false, "", &goal.executed_tools())
}

#[test]
fn verificador_recebe_as_ferramentas_que_o_texto_nao_cita() {
    let mut goal = GoalTracker::default();
    goal.record_tools("argo", Some("- [app:ok] mcp__vokia__save_item_plan"));
    goal.record_tools("argo", None);

    assert!(message(&goal).contains("argo:\n- [app:ok] mcp__vokia__save_item_plan"), "{}", message(&goal));
}

#[test]
fn evidencia_guarda_so_os_ultimos_turnos() {
    let mut goal = GoalTracker::default();
    for turn in 1..=5 {
        goal.record_tools("argo", Some(&format!("- turno-{turn}")));
    }

    let message = message(&goal);
    assert!(!message.contains("turno-2") && message.contains("turno-3") && message.contains("turno-5"), "{message}");
}
