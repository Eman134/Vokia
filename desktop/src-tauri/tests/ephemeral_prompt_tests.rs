use super::{ThreadPrompt, MESSAGES_TOTAL_BUDGET};
use crate::db::EphemeralMessage;
use crate::i18n::{self, Locale};

const ANCHOR: &str = "Flow ativo nesta thread: \"Software Engineer\"";
const LOCALE: Locale = Locale::PtBr;

fn message(id: i64, from: &str, text: &str) -> EphemeralMessage {
    EphemeralMessage {
        id,
        room_id: "r1".into(),
        from_agent: from.into(),
        to_agent: "user".into(),
        text: text.into(),
        activity: None,
        usage: None,
        created_at: id,
    }
}

fn prompt<'a>(history: &'a [EphemeralMessage], active: &'a str, text: &'a str) -> ThreadPrompt<'a> {
    ThreadPrompt { locale: LOCALE, flow_anchor: ANCHOR, history, active_agent_id: active, text, needs_auto_title: false }
}

fn section(key: &str) -> &'static str {
    i18n::text(LOCALE, key)
}

#[test]
fn sessao_nova_resume_o_antigo_mantem_o_recente_e_nao_repete_a_ancora() {
    let history: Vec<_> = (1..=8)
        .map(|id| message(id, if id % 2 == 1 { "user" } else { "flint" }, &format!("Mensagem número {id}")))
        .collect();
    let opening = prompt(&history, "argo", "quem compõe esse flow?").opening();
    assert!(opening.contains(section("ephemeral.olderHistory")));
    assert!(opening.contains(section("ephemeral.recentMessages")));
    assert!(opening.contains("Mensagem número 1") && opening.contains("Mensagem número 8"));
    assert!(!opening.contains(ANCHOR), "{opening}");
    assert!(opening.ends_with("quem compõe esse flow?"));
}

#[test]
fn sessao_nova_traz_as_etapas_de_trabalho_da_resposta_recente() {
    let mut reply = message(1, "flint", "Corrigi.");
    reply.activity = Some(r#"{"tools":[{"callId":"t1","name":"Edit","category":"edit","target":"src/pagamentos.rs","status":"ok"}]}"#.into());
    let opening = prompt(&[reply], "argo", "revise").opening();
    assert!(opening.contains("src/pagamentos.rs"), "{opening}");
}

#[test]
fn retomada_leva_a_ancora_e_so_o_que_os_outros_disseram_desde_a_ultima_fala() {
    let report = format!("Relatório\n{}\nFim completo.", "- linha do relatório\n".repeat(80));
    let history = [message(1, "argo", "Já vista."), message(2, "ember", "Pesquise."), message(3, "argo", &report)];
    let resumed = prompt(&history, "ember", "pode configurar").resumed();
    assert!(resumed.contains(ANCHOR));
    assert!(resumed.contains(section("ephemeral.otherAgentsUpdates")));
    assert!(resumed.contains("Fim completo."));
    assert!(!resumed.contains("Já vista."));
    assert!(!resumed.contains(section("ephemeral.olderHistory")));
}

#[test]
fn retomada_sem_novidade_omite_a_secao_dos_outros_agentes() {
    let history = [message(1, "argo", "Já processado."), message(2, "ember", "Concluído.")];
    let resumed = prompt(&history, "ember", "obrigado").resumed();
    assert!(!resumed.contains(section("ephemeral.otherAgentsUpdates")));
}

#[test]
fn mensagens_enormes_respeitam_o_orcamento_e_a_mais_nova_tem_prioridade() {
    let history: Vec<_> = (1..=4).map(|id| message(id, "argo", &format!("{id}{}", "a".repeat(20_000)))).collect();
    for text in [prompt(&history, "ember", "continue").resumed(), prompt(&history, "ember", "continue").opening()] {
        assert!(text.contains("\n…"));
        assert!(text.contains("4aaa"), "a mensagem mais nova precisa entrar");
        assert!(!text.contains("1aaa"));
        assert!(text.chars().count() < MESSAGES_TOTAL_BUDGET + 1_000);
    }
}
