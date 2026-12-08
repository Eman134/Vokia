use serde_json::json;

use super::backlog_tests::{world, World};

const LITERAL: &str = "Vídeo com Lola (vaquinha), Pipoca (pintinho), Tico (coelhinho) e Nino (raposinha).";
const ADJUSTMENT: &str = "Reduza para até 1 min";

fn user_request(world: &World, project: i64, id: &str) -> Option<String> {
    world
        .cards(project)
        .into_iter()
        .find(|card| card.id == id)
        .and_then(|card| card.user_request)
}

#[test]
fn card_criado_num_turno_do_usuario_guarda_o_texto_literal_e_o_de_protocolo_nao() {
    let world = world();
    let project = world.project("a");
    let ember = world.agent("ember", "Ember", project);

    ember.slot.begin(None, None, Some(LITERAL));
    let from_user = world.create(&ember, "Vídeo da Lola");
    ember.slot.end();
    ember.slot.begin(None, None, None);
    let from_protocol = world.create(&ember, "Outro card");
    ember.slot.end();

    assert_eq!(user_request(&world, project, &from_user).as_deref(), Some(LITERAL));
    assert_eq!(user_request(&world, project, &from_protocol), None);
}

#[test]
fn update_card_reescreve_a_descricao_sem_tocar_no_pedido_e_o_ajuste_do_usuario_se_soma() {
    let world = world();
    let project = world.project("a");
    let ember = world.agent("ember", "Ember", project);
    let lira = world.agent("lira", "Lira", project);
    ember.slot.begin(None, None, Some(LITERAL));
    let card = world.create(&ember, "Vídeo da Lola");
    ember.slot.end();

    lira.slot.begin(Some(&card), None, None);
    let summarized = world.call(
        &lira,
        "update_card",
        json!({ "id": card, "description": "Vídeo com 4 personagens." }),
    );
    lira.slot.end();
    ember.slot.begin(None, None, Some(ADJUSTMENT));
    let adjusted = world.call(&ember, "update_card", json!({ "id": card, "description": "Vídeo curto." }));
    let repeated = world.call(&ember, "update_card", json!({ "id": card, "title": "Vídeo da Lola" }));
    ember.slot.end();

    assert!(!summarized.is_error, "{}", summarized.text);
    assert!(!adjusted.is_error, "{}", adjusted.text);
    assert!(!repeated.is_error, "{}", repeated.text);
    assert_eq!(
        user_request(&world, project, &card).as_deref(),
        Some(format!("{LITERAL}\n\n---\n{ADJUSTMENT}").as_str())
    );
}

#[test]
fn read_card_mostra_o_pedido_literal_no_card_e_nas_etapas_do_plano() {
    let world = world();
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    axiom.slot.begin(None, None, Some(LITERAL));
    let card = world.create(&axiom, "Vídeo da Lola");
    axiom.slot.end();
    world.call(
        &axiom,
        "save_item_plan",
        json!({
            "item_id": card,
            "state": "vinculado",
            "proposal": "Resumo\n#lote 1|Roteiro|Roteiro pronto|Escrever cenas",
            "plan": { "id": card, "name": "Plano", "meta": "proposta aceita" },
            "agent": "axiom"
        }),
    );
    let stage = world
        .cards(project)
        .into_iter()
        .find(|item| item.parent.as_deref() == Some(card.as_str()))
        .map(|item| item.id)
        .expect("o plano vinculado deveria criar a etapa");

    let parent_text = world.call(&axiom, "read_card", json!({ "id": card })).text;
    let stage_text = world.call(&axiom, "read_card", json!({ "id": stage })).text;

    assert!(parent_text.contains(LITERAL), "{parent_text}");
    assert!(stage_text.contains(LITERAL), "{stage_text}");
}
