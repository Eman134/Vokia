use super::{
    evaluate_deterministic, parse_gate_json, DelegationCheckInput, DelegationSource,
    DelegationVerdict, HeuristicOutcome,
};

fn base_input<'a>() -> DelegationCheckInput<'a> {
    DelegationCheckInput {
        provider_id: "claude",
        from_agent: "ember",
        target_agent: "scout",
        request: "Liste todos os comandos da CLI do Vokia e suas flags.",
        visible_reply: "Vou pedir ao Scout para levantar isso.",
        original_user_text: "me mande todos os comandos da cli do vokia",
        source: DelegationSource::McpTool,
        is_parallel_batch: false,
    }
}

#[test]
fn rejects_self_delegation_and_pure_greeting_at_zero_tokens() {
    let mut self_del = base_input();
    self_del.target_agent = "ember";
    assert_eq!(
        evaluate_deterministic(&self_del),
        HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: false,
            wait_for_reply: false,
        })
    );

    let mut greeting = base_input();
    greeting.original_user_text = "oi!";
    assert_eq!(
        evaluate_deterministic(&greeting),
        HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: false,
            wait_for_reply: false,
        })
    );
}

#[test]
fn approves_broadcast_without_synthesis_for_simple_hi_and_with_synthesis_when_consolidating() {
    let mut broadcast_hi = base_input();
    broadcast_hi.original_user_text = "Quero que todos os agentes me mandem um oi";
    broadcast_hi.visible_reply = "Aguardando as respostas dos agentes para consolidar.";
    broadcast_hi.is_parallel_batch = true;
    assert_eq!(
        evaluate_deterministic(&broadcast_hi),
        HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: true,
            wait_for_reply: false,
        })
    );

    let mut consolidate = base_input();
    consolidate.original_user_text = "Analise o projeto com todos os agentes e consolide um plano";
    consolidate.visible_reply = "Deleguei em paralelo e estou aguardando para consolidar o resultado.";
    consolidate.is_parallel_batch = true;
    assert_eq!(
        evaluate_deterministic(&consolidate),
        HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: true,
            wait_for_reply: true,
        })
    );
}

#[test]
fn marks_vague_short_text_delegation_as_ambiguous_and_parses_gate_json() {
    let mut vague = base_input();
    vague.source = DelegationSource::TextFallback;
    vague.request = "veja isso";
    assert_eq!(evaluate_deterministic(&vague), HeuristicOutcome::Ambiguous);

    assert_eq!(
        parse_gate_json("```json\n{\"delegate\":true,\"wait\":true}\n```"),
        Some(DelegationVerdict {
            should_delegate: true,
            wait_for_reply: true,
        })
    );
    assert_eq!(
        parse_gate_json("{\"delegate\":false,\"wait\":true}"),
        Some(DelegationVerdict {
            should_delegate: false,
            wait_for_reply: false,
        })
    );
}

#[test]
fn waits_for_single_delegation_return_when_caller_expects_report_back() {
    let mut with_return_tag = base_input();
    with_return_tag.target_agent = "argo";
    with_return_tag.request =
        "Leia .maestri/roles e devolva por papel as regras. <retorno>Resumo por papel</retorno>";
    with_return_tag.visible_reply =
        "Pedi ao Argo que leia os papéis. Com o resumo em mãos, vou configurar o flow.";
    assert_eq!(
        evaluate_deterministic(&with_return_tag),
        HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: true,
            wait_for_reply: true,
        })
    );

    let handoff_only = base_input();
    assert_eq!(
        evaluate_deterministic(&handoff_only),
        HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: true,
            wait_for_reply: false,
        })
    );
}

#[test]
fn approves_portuguese_prose_fallback_for_extraction_and_ui_adjustments_at_zero_tokens() {
    let extraction = DelegationCheckInput {
        provider_id: "antigravity",
        from_agent: "ember",
        target_agent: "scout",
        request: "Vou delegar ao Scout a extração do post e do vídeo de `https://fxtwitter.com/joshiscoding/status/2135791210740817988` e a análise completa do conteúdo.",
        visible_reply: "Vou delegar ao Scout a extração do post e do vídeo.",
        original_user_text: "Consegue extrair o post e o video e analisar? fxtwitter.com/joshiscoding/status/2135791210740817988",
        source: DelegationSource::TextFallback,
        is_parallel_batch: false,
    };
    assert_eq!(
        evaluate_deterministic(&extraction),
        HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: true,
            wait_for_reply: false,
        })
    );

    let ui_fix = DelegationCheckInput {
        provider_id: "antigravity",
        from_agent: "ember",
        target_agent: "lumen",
        request: "Vou delegar ao Lumen a remoção do indicador de \"ritmo alto\" no modal de uso dos planos e o ajuste de posicionamento para abrir um pouco mais para a direita.",
        visible_reply: "Vou delegar ao Lumen a remoção do indicador de ritmo alto.",
        original_user_text: "Remova isso de ritmo alto no modal de uso dos planos e ajuste o posicionamento",
        source: DelegationSource::TextFallback,
        is_parallel_batch: false,
    };
    assert_eq!(
        evaluate_deterministic(&ui_fix),
        HeuristicOutcome::Decided(DelegationVerdict {
            should_delegate: true,
            wait_for_reply: false,
        })
    );
}
