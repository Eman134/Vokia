// Falhas cobertas: a resposta inteira copiada para a decisão, markdown no título, pergunta curta ("Você aprova?") sem o
// contexto da linha, ponto de "package.json" cortando a frase, "?" de URL ou de bloco de código tratado como pergunta
// (decisão aberta sem nada a perguntar), uma pergunta só virando rodada, pedido de aprovação copiando o texto todo e
// rodada acima do limite que o cartão aceita.
use crate::events::DecisionKind;
use crate::i18n::Locale;
use crate::mcp::MAX_QUESTIONS_PER_ROUND;
use crate::orchestrator::continuation::{is_waiting_for_human, reply_questions};

use super::human_wait_decision;

const TRIAGE: &str = "**Triagem T1**\n\nGravei o plano como proposto no card. O inventário abaixo vem só de leitura de código.\n\n\
1. **Núcleo**\n\n- `src/core`: registro e roteamento.\n\n\
4. **Riscos e decisões para você**\n\n\
- **Cobertura:** `handlers` e `registry` não têm testes.\n\
- **Documentação:** `docs/core.md` está desatualizado, por exemplo a assinatura de `deploy`. Proponho atualizar junto do lote 4. Você aprova?\n\
- **Ferramentas:** posso usar `jscpd` só pela linha de comando, sem adicionar dependência ao projeto? Se preferir, é uma mudança de `package.json` à parte.\n\
- **Meta numérica:** não há meta de redução definida, então o critério hoje é \"menor que a baseline\". Quer fixar um percentual?";

#[test]
fn triagem_com_varias_perguntas_vira_rodada_curta_sem_o_texto_inteiro() {
    let decision = human_wait_decision(TRIAGE, Locale::PtBr);

    assert_eq!(decision.kind, DecisionKind::Pergunta);
    assert_eq!(decision.title, "Triagem T1", "título sem markdown");
    assert!(decision.detail.is_empty(), "o texto já está na conversa: {}", decision.detail);
    let titles: Vec<&str> = decision.questions.iter().map(|question| question.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "Documentação: Proponho atualizar junto do lote 4. Você aprova?",
            "Ferramentas: posso usar jscpd só pela linha de comando, sem adicionar dependência ao projeto?",
            "Meta numérica: não há meta de redução definida, então o critério hoje é \"menor que a baseline\". Quer fixar um percentual?",
        ]
    );
    assert!(decision.questions.iter().all(|question| question.options.is_empty()), "perguntas abertas: o usuário escreve");
}

#[test]
fn interrogacao_em_url_ou_bloco_de_codigo_nao_espera_o_usuario() {
    let reply = "Apliquei o ajuste nos três frames.\n\n- O convite aponta para `https://discord.com/oauth2/authorize?client_id=ID&scope=bot`. Troque `ID` pelo ID real.\n\n```js\nconst ok = ready ? 1 : 0 // pronto?\n```";
    assert!(reply_questions(reply).is_empty(), "{:?}", reply_questions(reply));
    assert!(!is_waiting_for_human(reply));
}

#[test]
fn status_do_git_nao_e_pergunta() {
    let reply = "Verifiquei os dois arquivos.\n\n`git status` da raiz: só `?? saudacao.txt` e `?? despedida.txt`, e ??";
    assert!(reply_questions(reply).is_empty(), "{:?}", reply_questions(reply));
    assert!(!is_waiting_for_human(reply));
    assert_eq!(reply_questions("Crio o commit??"), ["Crio o commit??"]);
}

#[test]
fn uma_pergunta_so_fica_no_detalhe_sem_rodada() {
    let reply = "## Ajuste do menu\n\nTroquei o layout do menu lateral.\n\nPosso remover o item antigo de configurações?";
    let decision = human_wait_decision(reply, Locale::PtBr);

    assert_eq!(decision.kind, DecisionKind::Pergunta);
    assert_eq!(decision.title, "Ajuste do menu");
    assert_eq!(decision.detail, "Posso remover o item antigo de configurações?");
    assert!(decision.questions.is_empty());
}

#[test]
fn aprovacao_sem_pergunta_leva_so_o_ultimo_paragrafo() {
    let reply = "**Plano de migração**\n\nMapeei as 12 tabelas e os índices.\n\nAguardo sua aprovação para rodar a migração no banco de testes.";
    let decision = human_wait_decision(reply, Locale::PtBr);

    assert_eq!(decision.kind, DecisionKind::Aprovacao);
    assert_eq!(decision.title, "Plano de migração");
    assert_eq!(decision.detail, "Aguardo sua aprovação para rodar a migração no banco de testes.");
}

#[test]
fn rodada_respeita_o_limite_de_perguntas_do_cartao() {
    let reply = (1..=MAX_QUESTIONS_PER_ROUND + 3).map(|n| format!("- Item {n}: devo manter o módulo {n}?")).collect::<Vec<_>>().join("\n");
    let decision = human_wait_decision(&reply, Locale::PtBr);

    assert_eq!(decision.questions.len(), MAX_QUESTIONS_PER_ROUND);
    assert_eq!(decision.questions[0].title, "Item 1: devo manter o módulo 1?");
}

#[test]
fn pergunta_trivial_de_continuar_nao_espera_o_usuario() {
    assert!(!is_waiting_for_human("Terminei a primeira parte. Posso continuar?"));
}

#[test]
fn interrogacao_entre_aspas_em_relatorio_nao_espera_o_usuario() {
    let reply = "O lote 5 do T2 não pode ser fechado: encontrei 4 defeitos.\n\n\
1. D1: o leitor de tela anuncia \"Travado?\" a cada segundo.\n\
Reproduzir: deixar um agente em Pensando. Saem \"Ember · Travado?\" e 'Travado?' ou \u{201c}Travado?\u{201d} sem parar.";
    assert!(reply_questions(reply).is_empty(), "{:?}", reply_questions(reply));
    assert!(!is_waiting_for_human(reply));
    assert_eq!(
        reply_questions("It's ready. Can we merge \"PR #28\" now?"),
        ["It's ready. Can we merge \"PR #28\" now?"]
    );
}
