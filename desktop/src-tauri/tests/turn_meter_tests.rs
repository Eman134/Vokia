use serde_json::{json, Value};

use super::TurnMeter;
use crate::claude::stream::TurnUsage;

fn feed(meter: &mut TurnMeter, line: Value) {
    meter.push_line(line.to_string().as_bytes());
}

fn assistant(id: &str, cached: u64, output: u64, parent: Option<&str>) -> Value {
    json!({
        "type": "assistant",
        "parent_tool_use_id": parent,
        "message": { "id": id, "model": "claude-x", "usage": {
            "input_tokens": 10, "cache_read_input_tokens": cached, "cache_creation_input_tokens": 5, "output_tokens": output
        } }
    })
}

#[test]
fn turno_sem_chamada_nao_tem_parcial() {
    assert!(TurnMeter::default().partial().is_none());
}

#[test]
fn mensagem_repetida_conta_uma_vez_e_subagente_nao_muda_o_contexto() {
    let mut meter = TurnMeter::default();
    feed(&mut meter, assistant("m1", 100, 1, None));
    feed(&mut meter, assistant("m1", 100, 7, None));
    feed(&mut meter, assistant("m2", 900, 3, Some("tool-1")));
    meter.set_cost(Some(0.5));
    let usage = meter.partial().expect("uso parcial");
    assert_eq!(usage.api_calls, Some(2));
    assert_eq!(usage.output_tokens, Some(10));
    assert_eq!(usage.cached_input_tokens, Some(1_000));
    assert_eq!(usage.context_tokens, Some(115));
    assert_eq!(usage.cost_usd, Some(0.5));
}

#[test]
fn saida_das_ferramentas_e_medida_em_texto_e_em_blocos() {
    let mut meter = TurnMeter::default();
    feed(&mut meter, json!({ "type": "user", "message": { "content": [
        { "type": "tool_result", "content": "12345" },
        { "type": "tool_result", "content": [{ "type": "text", "text": "678" }, { "type": "image" }] },
        { "type": "text", "text": "ignorado" }
    ] } }));
    meter.push_line(b"lixo");
    let mut usage = TurnUsage::default();
    meter.stamp(&mut usage);
    assert_eq!(usage.tool_output_bytes, Some(8));
}
