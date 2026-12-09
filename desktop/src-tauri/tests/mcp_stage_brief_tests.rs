use serde_json::json;

use super::backlog_tests::{world, World};

// O executor de uma etapa lê o card dela (read_card / contexto do pedido): é ali que o 4W e a tarefa
// editados na página do plano precisam chegar, não só a meta que vira descrição do card.
const PROPOSAL: &str = "#plano-pronto\n\
#lote 1|Base|Criar a tabela de sessões|Criar tabela; Criar API\n\
#lote 2|Tela|Montar a tela de login|Formulário\n\
#roteiro 2|quem:axiom~apos:0~ctx:Usuário entra pela tela~arq:src/Login.vue, src/api.ts~passo:Desenhar o formulário~passo:Ligar à API~pronto:Login funciona~pronto:Erro aparece~nao:Não mexer no backend\n\
#lote 3|Revisão|Revisar tudo|Ler o diff\n\
#roteiro 3|quem:axiom~apos:1, 2";

fn stage_id(world: &World, project: i64, title: &str) -> String {
    world
        .cards(project)
        .into_iter()
        .find(|card| card.parent.is_some() && card.title == title)
        .map(|card| card.id)
        .unwrap_or_else(|| panic!("o plano vinculado deveria criar a etapa {title}"))
}

#[test]
fn read_card_da_etapa_traz_o_4w_e_a_tarefa_do_roteiro() {
    let world = world();
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    let card = world.create(&axiom, "Login");
    let saved = world.call(
        &axiom,
        "save_item_plan",
        json!({
            "item_id": card,
            "state": "vinculado",
            "proposal": PROPOSAL,
            "plan": { "id": card, "name": "Plano", "meta": "proposta aceita" },
            "agent": "axiom"
        }),
    );
    assert!(!saved.is_error, "{}", saved.text);

    let tela = world.call(&axiom, "read_card", json!({ "id": stage_id(&world, project, "Tela") })).text;
    for expected in [
        "<4w>",
        "O quê: Montar a tela de login",
        "Por quê: Usuário entra pela tela",
        "Onde: src/Login.vue, src/api.ts",
        "Quando: no início",
        "</4w>",
        "- Formulário",
        "Passos:\n1. Desenhar o formulário\n2. Ligar à API",
        "Pronto quando: Login funciona; Erro aparece",
        "Limites: Não mexer no backend",
    ] {
        assert!(tela.contains(expected), "faltou {expected:?} em:\n{tela}");
    }

    let base = world.call(&axiom, "read_card", json!({ "id": stage_id(&world, project, "Base") })).text;
    assert!(base.contains("O quê: Criar a tabela de sessões"), "{base}");
    assert!(base.contains("Quando: no início"), "{base}");
    assert!(base.contains("- Criar tabela\n- Criar API"), "{base}");
    assert!(!base.contains("Por quê:"), "etapa sem roteiro não inventa campos vazios:\n{base}");

    let revisao = world.call(&axiom, "read_card", json!({ "id": stage_id(&world, project, "Revisão") })).text;
    assert!(revisao.contains("Quando: depois das etapas 1, 2"), "{revisao}");

    let parent = world.call(&axiom, "read_card", json!({ "id": card })).text;
    assert!(!parent.contains("<4w>"), "o card pai lista as etapas, não o brief de uma delas:\n{parent}");
}

#[test]
fn editar_o_por_que_pelo_update_item_plan_chega_ao_card_da_etapa() {
    let world = world();
    let project = world.project("a");
    let axiom = world.agent("axiom", "Axiom", project);
    let card = world.create(&axiom, "Login");
    world.call(
        &axiom,
        "save_item_plan",
        json!({
            "item_id": card,
            "state": "vinculado",
            "proposal": PROPOSAL,
            "plan": { "id": card, "name": "Plano", "meta": "proposta aceita" },
            "agent": "axiom"
        }),
    );
    let edited = PROPOSAL.replace("ctx:Usuário entra pela tela", "ctx:Sessão precisa sobreviver ao reinício");
    let outcome = world.call(
        &axiom,
        "app_command_call",
        json!({ "name": "update_item_plan", "arguments": { "projectId": project, "itemId": card, "proposal": edited } }),
    );
    assert!(!outcome.is_error, "{}", outcome.text);

    let tela = world.call(&axiom, "read_card", json!({ "id": stage_id(&world, project, "Tela") })).text;
    assert!(tela.contains("Por quê: Sessão precisa sobreviver ao reinício"), "{tela}");
    assert!(!tela.contains("Usuário entra pela tela"), "{tela}");
}
