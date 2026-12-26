use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

use tauri::Manager;

use super::*;
use crate::agents::AgentRegistry;
use crate::events::DecisionKind;
use crate::db::{DbState, NewProject};
use crate::mcp::support::build_app;

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

const OLD_MARKER_LINES: &str =
    "Texto.\n#card criar Fantasma|x\n$contagem = 3\n@Lumen: revise isso";
const CHOICE_WITHOUT_OPTIONS: &str = "Uma decisão do tipo escolha precisa de opções.";

struct World {
    app: tauri::App,
    dir: PathBuf,
    project_id: i64,
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn world() -> World {
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-text-fallback-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::SeqCst)
    ));
    let app = build_app(&dir);
    let project_id = app
        .state::<DbState>()
        .db()
        .expect("banco de teste aberto")
        .insert_project(&NewProject {
            name: "a",
            symbol: "folder",
            description: "",
            path: "C:/projetos/a",
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("o projeto deveria ser criado")
        .id;
    World {
        app,
        dir,
        project_id,
    }
}

impl World {
    fn read(&self, with_tools: bool, speaker: &str, reply: &str) -> TextReply {
        let team = self
            .app
            .state::<AgentRegistry>()
            .team()
            .expect("o time padrão deveria carregar");
        let speaker = Agent::from_stored(speaker).expect("agente");
        let state = self.app.state::<AppState>();
        let context = TextContext {
            app: self.app.handle(),
            state: state.inner(),
            project_id: self.project_id,
            speaker: &speaker,
            item_id: None,
            team: &team,
            user_request: None,
        };
        read_reply(with_tools, &context, reply).expect("a leitura da resposta não deveria falhar")
    }

    fn cards(&self) -> Vec<crate::db::BacklogItem> {
        self.app
            .state::<DbState>()
            .db()
            .expect("banco de teste aberto")
            .list_backlog(self.project_id)
            .expect("backlog")
            .items
    }

    fn number(&self, name: &str) -> Option<i64> {
        let state = self.app.state::<AppState>();
        with_cache(state.inner(), self.project_id, |cache| {
            Ok(cache.number(name))
        })
        .expect("cache")
    }
}

#[test]
fn sem_mcp_card_criar_grava_o_card_do_agente_e_a_linha_some_do_texto() {
    let world = world();

    let reply = world.read(
        false,
        "argo",
        "Registrando.\n#card criar Revisar login|Checar o token\nPronto.",
    );

    assert_eq!(reply.visible, "Registrando.\nPronto.");
    assert!(reply.rejected.is_empty(), "{:?}", reply.rejected);
    assert!(reply.cards.changed);
    assert_eq!(
        reply.cards.confirmations,
        ["Card T1 criado: Revisar login."]
    );
    let cards = world.cards();
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0].title, "Revisar login");
    assert_eq!(cards[0].origin, "agente");
}

#[test]
fn sem_mcp_card_mover_leva_o_card_do_proprio_agente_para_a_coluna() {
    let world = world();
    world.read(false, "argo", "#card criar Um");

    let reply = world.read(false, "argo", "#card mover T1|In progress");

    assert!(reply.rejected.is_empty(), "{:?}", reply.rejected);
    assert_eq!(
        reply.cards.confirmations,
        ["Card T1 movido para In progress."]
    );
    assert_eq!(world.cards()[0].column.as_deref(), Some("In progress"));
}

#[test]
fn sem_mcp_decisao_vira_decisao_para_subir_e_a_linha_some_do_texto() {
    let world = world();

    let reply = world.read(
        false,
        "argo",
        "Preciso decidir.\n#decisao escolha|Qual caminho?|Com detalhe|A;B",
    );
    let decision = reply.decision.expect("a linha #decisao deveria ser lida");

    assert_eq!(decision.title, "Qual caminho?");
    assert_eq!(decision.detail, "Com detalhe");
    assert_eq!(decision.options, ["A", "B"]);
    assert_eq!(reply.visible, "Preciso decidir.");
    assert!(world.cards().is_empty());
}

#[test]
fn com_mcp_decisao_em_texto_tambem_vira_decisao_e_a_linha_some_do_texto() {
    let world = world();

    let reply = world.read(
        true,
        "argo",
        "Preciso decidir.
#decisao escolha|Qual caminho?|Com detalhe|A;B",
    );
    let decision = reply.decision.expect("a linha #decisao deveria ser lida com ferramentas");

    assert_eq!(decision.kind, DecisionKind::Escolha);
    assert_eq!(decision.title, "Qual caminho?");
    assert_eq!(decision.options, ["A", "B"]);
    assert_eq!(reply.visible, "Preciso decidir.");
    assert!(reply.rejected.is_empty(), "{:?}", reply.rejected);
}

#[test]
fn decisao_malformada_e_recusada_com_o_motivo_e_nao_aparece_no_texto() {
    let world = world();

    for with_tools in [false, true] {
        let reply = world.read(with_tools, "argo", "Vou perguntar.
#decisao escolha|Qual?|Contexto|");

        assert!(reply.decision.is_none());
        assert_eq!(reply.rejected, [CHOICE_WITHOUT_OPTIONS], "com ferramentas: {with_tools}");
        assert_eq!(reply.visible, "Vou perguntar.");
    }
}

#[test]
fn decisao_com_tipo_desconhecido_ou_sem_titulo_e_recusada() {
    let world = world();

    let unknown = world.read(false, "argo", "#decisao talvez|Qual?||A;B");
    let untitled = world.read(false, "argo", "#decisao pergunta|  ||");

    assert!(unknown.rejected[0].starts_with("Tipo de decisão inválido."), "{:?}", unknown.rejected);
    assert_eq!(untitled.rejected, ["O título da decisão não pode ser vazio."]);
}

#[test]
fn decisao_malformada_recusa_a_resposta_inteira_e_nada_e_gravado() {
    let world = world();

    let reply = world.read(false, "argo", "#card criar Fantasma|x
$bom = 1
#decisao escolha|Qual?||");

    assert!(!reply.cards.changed);
    assert!(world.cards().is_empty());
    assert_eq!(world.number("bom"), None);
}

#[test]
fn sem_mcp_variavel_de_texto_altera_o_cache_e_conta_como_avanco() {
    let world = world();

    let reply = world.read(false, "argo", "Feito.\n$contagem = 3");

    assert_eq!(reply.visible, "Feito.");
    assert!(reply.rejected.is_empty(), "{:?}", reply.rejected);
    assert!(reply.applied.created_variable);
    assert_eq!(reply.applied.accepted.len(), 1);
    assert_eq!(world.number("contagem"), Some(3));
}

#[test]
fn sem_mcp_nome_do_colega_com_dois_pontos_delega_e_a_linha_some_do_texto() {
    let world = world();

    let reply = world.read(false, "argo", "Preciso de revisão.\n@Lumen: revise o login");

    assert_eq!(reply.visible, "Preciso de revisão.");
    assert_eq!(
        reply.delegation,
        Some((
            Agent::from_stored("lumen").expect("agente"),
            "revise o login".to_string()
        ))
    );
}

#[test]
fn sem_mcp_uma_linha_invalida_recusa_a_resposta_inteira_e_nada_e_gravado() {
    let world = world();

    let reply = world.read(false, "argo", "$ok = 1\n#card criar |sem título");

    assert_eq!(reply.rejected, ["o título do card não pode ser vazio"]);
    assert!(!reply.cards.changed);
    assert!(world.cards().is_empty());
}

#[test]
fn sem_mcp_marcador_de_variavel_mal_formado_e_recusado_sem_gravar_o_resto() {
    let world = world();

    let reply = world.read(false, "argo", "$bom = 1\n$ruim");

    assert!(!reply.rejected.is_empty());
    assert_eq!(world.number("bom"), None);
    assert!(reply.applied.accepted.is_empty());
}

#[test]
fn com_mcp_so_a_linha_de_mencao_age_e_as_outras_aparecem_como_texto_sem_executar() {
    let world = world();

    let reply = world.read(true, "argo", OLD_MARKER_LINES);

    assert_eq!(reply.delegation, Some((lumen(), "revise isso".to_string())));
    assert_eq!(
        reply.visible,
        "Texto.\n#card criar Fantasma|x\n$contagem = 3"
    );
    assert!(reply.decision.is_none());
    assert!(reply.rejected.is_empty());
    assert!(reply.applied.accepted.is_empty() && !reply.applied.created_variable);
    assert!(!reply.cards.changed && reply.cards.confirmations.is_empty());
    assert!(world.cards().is_empty());
    assert_eq!(world.number("contagem"), None);
}

fn lumen() -> Agent {
    Agent::from_stored("lumen").expect("agente")
}

#[test]
fn com_mcp_mencao_de_agente_real_delega_e_a_linha_sai_da_fala() {
    let world = world();

    let reply = world.read(true, "argo", "Preciso de revisão.\n@Lumen: revise o login");

    assert_eq!(
        reply.delegation,
        Some((lumen(), "revise o login".to_string()))
    );
    assert_eq!(reply.visible, "Preciso de revisão.");
}

#[test]
fn com_mcp_so_a_mencao_nao_deixa_fala_do_agente() {
    let world = world();

    let reply = world.read(true, "argo", "@Lumen: lumen oi");

    assert_eq!(reply.delegation, Some((lumen(), "lumen oi".to_string())));
    assert_eq!(reply.visible, "");
}

#[test]
fn com_mcp_mencao_de_quem_nao_existe_ou_de_si_mesmo_ou_sem_pedido_fica_texto() {
    let world = world();

    for text in [
        "@Fantasma: faça isso",
        "@Argo: faça isso",
        "@Lumen:",
        "@Lumen sem dois pontos",
    ] {
        let reply = world.read(true, "argo", text);

        assert!(reply.delegation.is_none(), "{text}");
        assert_eq!(reply.visible, text);
    }
}

#[test]
fn com_mcp_a_ultima_mencao_valida_vale() {
    let world = world();

    let reply = world.read(
        true,
        "argo",
        "@Fantasma: x\n@Lumen: primeiro\n@Lumen: segundo",
    );

    assert_eq!(reply.delegation, Some((lumen(), "segundo".to_string())));
}

#[test]
fn sem_mcp_a_mencao_segue_delegando_e_a_linha_continua_saindo_do_texto() {
    let world = world();

    let reply = world.read(false, "argo", "Preciso.\n@Lumen: revise");

    assert_eq!(reply.delegation, Some((lumen(), "revise".to_string())));
    assert_eq!(reply.visible, "Preciso.");
}
