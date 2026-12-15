use serde_json::{json, Value};

use super::backlog_tests::{world, Caller, World};
use super::*;
use crate::task::{Change, VarValue};

const NO_VARIABLES: &str =
    "Esta tarefa não usa variáveis: não há o que registrar. Responda só com texto.";
const EMPTY_LISTING: &str = "- none";

fn open_exchange(who: &Caller) {
    who.slot.begin(None, None, None);
    who.slot.enable_variables();
}

fn set(world: &World, who: &Caller, name: &str, value: Value) -> super::backlog_tests::Outcome {
    world.call(
        who,
        "set_variable",
        json!({ "name": name, "op": "set", "value": value }),
    )
}

fn listing(world: &World, who: &Caller) -> String {
    world.call(who, "get_variables", json!({})).text
}

#[test]
fn sem_variaveis_na_troca_set_variable_explica_e_nada_e_gravado() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);

    Argo.slot.begin(None, None, None);
    let outcome = set(&world, &Argo, "contagem", json!(1));

    assert!(outcome.is_error);
    assert_eq!(outcome.text, NO_VARIABLES);
    assert_eq!(listing(&world, &Argo), EMPTY_LISTING);
    assert!(Argo.slot.end().variables.accepted.is_empty());
}

#[test]
fn set_cria_a_variavel_e_o_slot_leva_o_que_foi_aceito_para_o_orquestrador() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);

    open_exchange(&Argo);
    let outcome = set(&world, &Argo, "contagem", json!(3));
    let effects = Argo.slot.end().variables;

    assert!(!outcome.is_error, "{}", outcome.text);
    assert_eq!(outcome.text, "Variável contagem registrada.");
    assert_eq!(
        effects.accepted,
        [Change::Set {
            name: "contagem".to_string(),
            value: VarValue::Number(3),
            share: true,
        }]
    );
    assert!(effects.created_variable);
    assert!(!effects.changed_value);
    assert_eq!(
        listing(&world, &Argo),
        "- contagem (número, shared): 3"
    );
}

#[test]
fn texto_numerico_vira_numero_e_a_mudanca_de_valor_marca_changed_value() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);

    open_exchange(&Argo);
    set(&world, &Argo, "n", json!(1));
    Argo.slot.end();
    open_exchange(&Argo);
    let outcome = set(&world, &Argo, "n", json!("2"));
    let effects = Argo.slot.end().variables;

    assert!(!outcome.is_error, "{}", outcome.text);
    assert!(!effects.created_variable);
    assert!(effects.changed_value);
    assert_eq!(listing(&world, &Argo), "- n (número, shared): 2");
}

#[test]
fn recusa_volta_como_is_error_nao_grava_e_nao_entra_nos_efeitos() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);
    open_exchange(&Argo);
    set(&world, &Argo, "n", json!(1));
    Argo.slot.end();

    open_exchange(&Argo);
    let outcome = set(&world, &Argo, "n", json!("abc"));
    let effects = Argo.slot.end().variables;

    assert!(outcome.is_error);
    assert_eq!(
        outcome.text,
        "Variável recusada: a variável n é número; o valor enviado é texto."
    );
    assert!(effects.accepted.is_empty());
    assert!(!effects.created_variable && !effects.changed_value);
    assert_eq!(listing(&world, &Argo), "- n (número, shared): 1");
}

#[test]
fn cada_chamada_grava_sozinha_e_uma_recusa_depois_nao_desfaz_a_anterior() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);

    open_exchange(&Argo);
    let first = set(&world, &Argo, "a", json!("um"));
    let second = set(&world, &Argo, "Inválido", json!("dois"));
    let effects = Argo.slot.end().variables;

    assert!(!first.is_error);
    assert!(second.is_error);
    assert_eq!(effects.accepted.len(), 1);
    assert_eq!(listing(&world, &Argo), "- a (texto, shared): um");
}

#[test]
fn variavel_nasce_compartilhada_e_outro_agente_le_e_altera() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);
    let Lumen = world.agent("Lumen", "Lumen", project);
    open_exchange(&Argo);
    open_exchange(&Lumen);
    set(&world, &Argo, "tema", json!("x"));

    let seen = listing(&world, &Lumen);
    let write = set(&world, &Lumen, "tema", json!("y"));

    assert_eq!(seen, "- tema (texto, shared): x");
    assert!(!write.is_error, "{}", write.text);
    assert_eq!(listing(&world, &Argo), "- tema (texto, shared): y");
}

#[test]
fn variavel_privada_so_quando_pedida_e_continua_isolada_de_outro_agente() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);
    let Lumen = world.agent("Lumen", "Lumen", project);
    open_exchange(&Argo);
    open_exchange(&Lumen);
    let created = world.call(
        &Argo,
        "set_variable",
        json!({ "name": "rascunho", "op": "set", "value": "x", "share": false }),
    );

    let hidden = listing(&world, &Lumen);
    let write = set(&world, &Lumen, "rascunho", json!("y"));
    let append = world.call(
        &Lumen,
        "set_variable",
        json!({ "name": "rascunho", "op": "append", "value": "z" }),
    );

    assert!(!created.is_error, "{}", created.text);
    assert_eq!(listing(&world, &Argo), "- rascunho (texto, priv): x");
    assert_eq!(hidden, EMPTY_LISTING);
    assert!(write.is_error);
    assert!(
        write.text.to_lowercase().contains("é privada de Argo"),
        "{}",
        write.text
    );
    assert!(append.is_error);
    assert!(
        append.text.to_lowercase().contains("é privada de Argo"),
        "{}",
        append.text
    );
}

#[test]
fn share_so_vale_ao_criar_e_nao_publica_variavel_privada_existente() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);
    let Lumen = world.agent("Lumen", "Lumen", project);
    open_exchange(&Argo);
    open_exchange(&Lumen);
    world.call(
        &Argo,
        "set_variable",
        json!({ "name": "rascunho", "op": "set", "value": "x", "share": false }),
    );

    let again = world.call(
        &Argo,
        "set_variable",
        json!({ "name": "rascunho", "op": "set", "value": "z", "share": true }),
    );

    assert!(!again.is_error, "{}", again.text);
    assert_eq!(listing(&world, &Lumen), EMPTY_LISTING);
    assert_eq!(listing(&world, &Argo), "- rascunho (texto, priv): z");
}

#[test]
fn append_nasce_compartilhada_e_outro_agente_acrescenta_na_mesma_lista() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);
    let Lumen = world.agent("Lumen", "Lumen", project);
    open_exchange(&Argo);
    open_exchange(&Lumen);
    let append = |who: &Caller, item: &str| {
        world.call(
            who,
            "set_variable",
            json!({ "name": "animais", "op": "append", "value": item }),
        )
    };

    append(&Argo, "gato");
    let second = append(&Lumen, "cão");

    assert!(!second.is_error, "{}", second.text);
    assert_eq!(
        listing(&world, &Argo),
        "- animais (lista, shared): gato, cão"
    );
}

#[test]
fn append_privado_so_quando_pedido_nao_aparece_para_outro_agente() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);
    let Lumen = world.agent("Lumen", "Lumen", project);
    open_exchange(&Argo);
    open_exchange(&Lumen);

    world.call(
        &Argo,
        "set_variable",
        json!({ "name": "notas", "op": "append", "value": "a", "share": false }),
    );

    assert_eq!(listing(&world, &Argo), "- notas (lista, priv): a");
    assert_eq!(listing(&world, &Lumen), EMPTY_LISTING);
}

#[test]
fn operacao_e_valores_invalidos_sao_recusados_sem_gravar() {
    let world = world();
    let project = world.project("a");
    let Argo = world.agent("Argo", "Argo", project);
    open_exchange(&Argo);
    let call = |op: &str, value: Value| {
        world.call(
            &Argo,
            "set_variable",
            json!({ "name": "v", "op": op, "value": value }),
        )
    };

    let cases = [
        (
            call("apagar", json!("x")),
            "Operação inválida. Use set ou append.",
        ),
        (call("set", json!("   ")), "O valor não pode ser vazio."),
        (
            call("set", json!(1.5)),
            "O valor numérico precisa ser um inteiro.",
        ),
        (
            call("set", json!(["a"])),
            "O valor precisa ser um texto ou um número inteiro.",
        ),
        (call("append", json!("")), "O valor não pode ser vazio."),
    ];

    for (outcome, text) in cases {
        assert!(outcome.is_error, "{text}");
        assert_eq!(outcome.text, text);
    }
    assert_eq!(listing(&world, &Argo), EMPTY_LISTING);
}

#[test]
fn variaveis_de_um_projeto_nao_aparecem_no_outro() {
    let world = world();
    let first = world.project("a");
    let second = world.project("b");
    let in_first = world.agent("Argo", "Argo", first);
    let in_second = world.agent("Argo", "Argo", second);
    open_exchange(&in_first);

    set(&world, &in_first, "v", json!("x"));

    assert_eq!(listing(&world, &in_first), "- v (texto, shared): x");
    assert_eq!(listing(&world, &in_second), EMPTY_LISTING);
}

#[test]
fn project_id_e_agent_nos_argumentos_sao_ignorados() {
    let world = world();
    let first = world.project("a");
    let second = world.project("b");
    let Argo = world.agent("Argo", "Argo", first);
    let other = world.agent("Argo", "Argo", second);
    open_exchange(&Argo);

    world.call(
        &Argo,
        "set_variable",
        json!({ "name": "v", "op": "set", "value": "x", "project_id": second, "agent": "Lumen" }),
    );

    assert_eq!(listing(&world, &Argo), "- v (texto, shared): x");
    assert_eq!(listing(&world, &other), EMPTY_LISTING);
}

#[test]
fn absorb_soma_os_efeitos_de_variavel_de_varias_tentativas() {
    let accepted = |name: &str| Change::Set {
        name: name.to_string(),
        value: VarValue::Number(1),
        share: true,
    };
    let mut collected = ExchangeOutcome::default();
    collected.variables.accepted.push(accepted("a"));
    collected.variables.created_variable = true;
    let mut next = ExchangeOutcome::default();
    next.variables.accepted.push(accepted("b"));
    next.variables.changed_value = true;

    collected.absorb(next);

    assert_eq!(collected.variables.accepted.len(), 2);
    assert!(collected.variables.created_variable);
    assert!(collected.variables.changed_value);
}
