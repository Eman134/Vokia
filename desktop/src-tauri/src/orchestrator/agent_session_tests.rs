use std::path::PathBuf;
use tauri::Manager;
use crate::agents::Agent;
use crate::db::DbState;
use crate::session_key::SessionKey;
use super::super::fallback::OverrideReason;
use super::handoff::{detect_previous_provider, load_handoff_messages, record_provider_switch_card_activity};
use super::opening::card_conversation;
use super::provider_session::{decode_provider_session, encode_provider_session};
use super::session::AgentSession;
use super::session_store::{Attempt, Place, SessionStore};
use super::tool_access::tool_scope;
use crate::db::NewProject;
use crate::mcp::support;

#[test]
fn tok4_provider_sessions_are_scoped_and_prefixed_ids_are_not_claude_resumes() {
    let session_id = "sid:with:colon";
    let stored = encode_provider_session("opencode", "model-a", Some("item-1"), session_id);

    assert_eq!(stored, "opencode:model-a:item-1:sid:with:colon");
    assert_eq!(
        decode_provider_session(&stored, "opencode", "model-a", Some("item-1")),
        Some(session_id.to_string())
    );
    assert_eq!(decode_provider_session(&stored, "opencode", "model-a", Some("item-2")), None);
    assert_eq!(decode_provider_session(&stored, "opencode", "model-a", None), None);
    assert_eq!(decode_provider_session(&stored, "antigravity", "model-a", Some("item-1")), None);
    assert_eq!(decode_provider_session(&stored, "opencode", "model-b", Some("item-1")), None);

    let data_dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-claude-session-filter-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&data_dir).unwrap();
    let app = support::build_app(&data_dir);
    let project_id = app
        .state::<DbState>()
        .db()
        .expect("banco de teste")
        .insert_project(&NewProject {
            name: "sessao",
            symbol: "folder",
            description: "",
            path: "C:/test/project",
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto de teste")
        .id;
    let store = SessionStore {
        app: app.handle(),
        key: SessionKey { project_id, agent: Agent::ember() },
    };
    store.save(&stored).expect("sessão prefixada deve ser gravada");
    let mut session = AgentSession::default();
    let place = Place::for_preload(PathBuf::from("C:/test/project"), crate::permissions::ExecutionMode::Auto);
    let provider_key = ("claude".to_string(), "model-a".to_string());

    let attempt = support::run(session.first_attempt(&store, &place, &provider_key))
        .expect("o filtro de sessão Claude deve ser avaliado");

    assert!(matches!(attempt, Some(Attempt::Open)));
    assert_eq!(session.session_id, None);
    drop(store);
    drop(app);
    let _ = std::fs::remove_dir_all(&data_dir);
}

#[test]
fn ember_lider_geral_e_lideres_de_time_coordenam_e_os_demais_trabalham() {
    use crate::db::{OrchestrationSettings, OrchestrationSnapshot, Team as OrchTeam};
    use crate::mcp::ToolScope;

    let team = |id: &str, leader: &str| OrchTeam {
        id: id.into(),
        name: id.into(),
        position: 0,
        leader_agent: Some(leader.into()),
        instructions: String::new(),
        final_validation: String::new(),
        start_x: None,
        start_y: None,
        end_x: None,
        end_y: None,
        judge_full_flow: false,
    };
    let snapshot = OrchestrationSnapshot {
        settings: OrchestrationSettings {
            leader_agent: "argo".to_string(),
            ..Default::default()
        },
        layers: Vec::new(),
        teams: vec![team("produto", "triage")],
        placements: Vec::new(),
        edges: Vec::new(),
        gateways: Vec::new(),
        task_stages: Vec::new(),
    };
    let agent = |id: &str| Agent::from_stored(id).expect("agente");

    assert_eq!(tool_scope(Some(&snapshot), &Agent::ember()), ToolScope::Coordinator);
    assert_eq!(tool_scope(Some(&snapshot), &agent("argo")), ToolScope::Coordinator);
    assert_eq!(tool_scope(Some(&snapshot), &agent("triage")), ToolScope::Coordinator);
    assert_eq!(tool_scope(Some(&snapshot), &agent("flint")), ToolScope::Worker);
    assert_eq!(tool_scope(None, &agent("argo")), ToolScope::Coordinator, "sem mapa o líder padrão é o Argo");
    assert_eq!(tool_scope(None, &agent("flint")), ToolScope::Worker);
}

#[test]
fn detect_previous_provider_identifica_troca_sem_falso_positivo_no_resume_claude() {
    let claude = ("claude".to_string(), "sonnet".to_string());
    let codex = ("codex".to_string(), "gpt-5.3-codex".to_string());
    let claude_opus = ("claude".to_string(), "opus".to_string());

    // Retomada normal do mesmo provedor Claude (session_id nu sem ':') não é troca.
    assert_eq!(
        detect_previous_provider(None, None, Some("sess-claude-123"), &claude),
        None
    );
    // Troca de Claude (session_id nu) para Codex é detectada.
    assert_eq!(
        detect_previous_provider(None, None, Some("sess-claude-123"), &codex),
        Some(("claude".to_string(), String::new()))
    );
    // Fallback imediato (failed_from) tem prioridade.
    assert_eq!(
        detect_previous_provider(Some(&claude), None, None, &codex),
        Some(claude.clone())
    );
    // Troca de modelo dentro do mesmo provedor via sessão ativa.
    assert_eq!(
        detect_previous_provider(None, Some(&claude), None, &claude_opus),
        Some(claude.clone())
    );
    // Sessão prefixada de outro provedor detecta troca.
    assert_eq!(
        detect_previous_provider(
            None,
            None,
            Some("codex:gpt-5.3-codex:item-1:sid-1"),
            &claude
        ),
        Some(codex)
    );
}

#[test]
fn record_provider_switch_registra_origem_e_destino_na_atividade_do_card() {
    use crate::db::NewCard;

    let data_dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-provider-switch-card-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&data_dir).unwrap();
    let app = support::build_app(&data_dir);
    let db_state = app.state::<DbState>();
    let db = db_state.db().expect("banco de teste");
    let project = db
        .insert_project(&NewProject {
            name: "handoff-card",
            symbol: "folder",
            description: "",
            path: "C:/test/handoff-card",
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto");
    let card = db
        .create_card(
            project.id,
            &NewCard {
                title: "Troca de provedor".into(),
                description: Some("Card de teste".into()),
                origin: "usuario".into(),
                links: Vec::new(),
            },
        )
        .expect("card");

    record_provider_switch_card_activity(
        app.handle(),
        project.id,
        &card.id,
        &("claude".to_string(), "sonnet".to_string()),
        &("codex".to_string(), "gpt-5.3-codex".to_string()),
        Some(OverrideReason::UsageLimit),
    );

    let updated = db.read_card(project.id, &card.id).expect("card atualizado");
    let last = updated.activity.last().expect("atividade registrada");
    assert!(
        last.text.contains("claude (sonnet)")
            && last.text.contains("codex (gpt-5.3-codex)")
            && last.text.contains("limite de uso"),
        "atividade inesperada: {}",
        last.text
    );

    drop(app);
    let _ = std::fs::remove_dir_all(&data_dir);
}

#[test]
fn handoff_historico_nao_perde_mensagens_e_purga_saida_de_terminal_grande() {
    let data_dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-handoff-history-{}-{}",
        std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
    ));
    std::fs::create_dir_all(&data_dir).unwrap();
    let app = support::build_app(&data_dir);
    let db_state = app.state::<DbState>();
    let db = db_state.db().expect("banco de teste");
    let project = db
        .insert_project(&NewProject {
            name: "handoff-historico",
            symbol: "folder",
            description: "",
            path: "C:/test/handoff-historico",
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("projeto");
    let card = db
        .create_card(
            project.id,
            &crate::db::NewCard {
                title: "Historico longo".into(),
                description: None,
                origin: "usuario".into(),
                links: Vec::new(),
            },
        )
        .expect("card");
    let cargo_output = format!(
        "```\n{}error[E0425]: cannot find value `fatal_marker` in this scope\n{}test result: FAILED. 41 passed; 1 failed\n```",
        "   Compiling crate-ruidosa v0.1.0\n".repeat(300),
        "linha de log irrelevante numero 1234567890\n".repeat(300),
    );
    assert!(cargo_output.len() > 4_096);
    for index in 0..30u64 {
        let text = if index == 5 { cargo_output.clone() } else { format!("Mensagem {index} do historico") };
        db.insert_message(
            project.id,
            crate::events::Speaker::from(Agent::argo()),
            crate::events::Speaker::User,
            &text,
            index,
            None,
            Some(&card.id),
            None,
            None,
            None,
        )
        .expect("mensagem");
    }

    let messages = load_handoff_messages(Some(db), project.id, &Agent::argo(), Some(&card.id), None);

    assert_eq!(messages.len(), 30, "nenhuma mensagem do card pode ser descartada antes da árvore de resumos");
    let terminal = &messages[5].text;
    assert!(terminal.chars().count() <= 1_500, "saída de terminal voltou inteira: {} chars", terminal.chars().count());
    assert!(terminal.matches("linha de log irrelevante").count() < 20, "as 300 linhas de log deveriam ter virado início e fim: {terminal}");
    assert!(terminal.contains("fatal_marker") || terminal.contains("FAILED"), "o erro precisa sobreviver: {terminal}");

    drop(app);
    let _ = std::fs::remove_dir_all(&data_dir);
}

#[test]
fn alternar_entre_cards_na_mesma_instancia_retoma_a_conversa_de_cada_um() {
    let data_dir = crate::test_dirs::temp_dir().join(format!("vokia-card-switch-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&data_dir).unwrap();
    let app = support::build_app(&data_dir);
    let project_id = app.state::<DbState>().db().expect("banco").insert_project(&NewProject {
        name: "troca", symbol: "folder", description: "", path: "C:/test/project", origin_kind: "folder", origin_repo: None,
    }).expect("projeto").id;
    let store = SessionStore { app: app.handle(), key: SessionKey { project_id, agent: Agent::from_stored("lumen").expect("agente") } };
    let provider_key = ("claude".to_string(), "model-a".to_string());
    let place = |item: &str| Place { dir: PathBuf::from("C:/test/project"), item_id: Some(item.to_string()), mode: crate::permissions::ExecutionMode::Auto };
    let mut session = AgentSession::default();
    let first_place = place("A");
    store.save("sessao-A").unwrap();
    session.session_id = Some("sessao-A".to_string());
    support::run(session.first_attempt(&store, &first_place, &provider_key)).unwrap();

    support::run(session.first_attempt(&store, &place("B"), &provider_key)).unwrap();
    assert_eq!(session.session_id, None, "card novo não herda a conversa do anterior");
    assert_eq!(store.load().unwrap(), None);
    store.save("sessao-B").unwrap();
    session.session_id = Some("sessao-B".to_string());

    support::run(session.first_attempt(&store, &place("A"), &provider_key)).unwrap();
    assert_eq!(session.session_id.as_deref(), Some("sessao-A"), "voltar ao card A retoma a conversa dele");
    assert_eq!(store.load().unwrap().as_deref(), Some("sessao-A"));

    support::run(session.first_attempt(&store, &place("B"), &provider_key)).unwrap();
    assert_eq!(session.session_id.as_deref(), Some("sessao-B"));
    drop(store);
    drop(app);
    let _ = std::fs::remove_dir_all(&data_dir);
}

#[test]
fn cada_modo_de_execucao_com_flags_proprias_pede_outra_sessao() {
    use crate::permissions::ExecutionMode::{Auto, Bypass, Manual, Planning};
    let place = |mode| Place::for_preload(PathBuf::from("C:/test/project"), mode);

    assert!(place(Manual) != place(Auto), "Manual não pré-aprova Edit/Write como Auto");
    assert!(place(Auto) != place(Planning));
    assert!(place(Auto) != place(Bypass));
}

#[test]
fn sessao_gira_pelo_tamanho_do_contexto_mesmo_sem_janela_informada() {
    use crate::orchestrator::session_policy::{rotation_due, ContextLoad, SESSION_ROTATE_CONTEXT_TOKENS};

    let load = |tokens| ContextLoad { tokens, window: None };

    assert!(!rotation_due(1, &load(SESSION_ROTATE_CONTEXT_TOKENS - 1), None));
    assert!(rotation_due(1, &load(SESSION_ROTATE_CONTEXT_TOKENS), None));
}

// Falhas cobertas: thread convertida em card abrindo sessão sem a conversa; pedido atual repetido no prompt; fala de
// outro card misturada; card longo levando a conversa inteira.
#[test]
fn sessao_nova_no_card_abre_com_a_conversa_ja_gravada_nele() {
    let data_dir = crate::test_dirs::temp_dir().join(format!("vokia-card-opening-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&data_dir).unwrap();
    let app = support::build_app(&data_dir);
    let state = app.state::<DbState>();
    let db = state.db().expect("banco");
    let project_id = db.insert_project(&NewProject {
        name: "abertura", symbol: "folder", description: "", path: "C:/test/project", origin_kind: "folder", origin_repo: None,
    }).expect("projeto").id;
    let mut time = 0u64;
    let mut say = |item: &str, text: &str| {
        time += 1;
        db.insert_message(project_id, crate::events::Speaker::User, crate::events::Speaker::User, text, time, None, Some(item), None, None, None).expect("mensagem");
    };
    for index in 0..12 {
        say("T1", &format!("fala número {index:02}"));
    }
    say("T1", "A moeda da loja é o Real.");
    say("T2", "assunto de outro card");
    say("T1", "Qual moeda\neu escolhi?");

    let opening = card_conversation(db, project_id, &Agent::ember(), "T1", "request: Qual moeda\neu escolhi?", crate::i18n::Locale::PtBr);

    assert!(opening.contains("A moeda da loja é o Real."), "{opening}");
    assert!(!opening.contains("Qual moeda"), "o pedido atual já está no prompt: {opening}");
    assert!(!opening.contains("outro card"), "{opening}");
    assert!(!opening.contains("fala número 04") && opening.contains("fala número 05"), "só as últimas falas: {opening}");
    assert!(card_conversation(db, project_id, &Agent::ember(), "T3", "", crate::i18n::Locale::PtBr).is_empty());

    drop(app);
    let _ = std::fs::remove_dir_all(&data_dir);
}
