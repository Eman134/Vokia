use std::fs;
use std::path::PathBuf;

use std::path::Path;
use super::limits::{retry_delay_ms, IDLE_MIN_NEW_TURNS, IDLE_REVIEW_SECS, MAX_WORK_STEPS};
use super::parse::{ParsedMemoryOp, ParsedReviewOutput, ParsedSkillSuggestion, parse_review_response};
use super::persist::{persist_review_output, ReviewProvenance, ReviewTarget};
use super::cleanup::propose_stale_memory_cleanup;
use super::prompt::{build_review_prompt, prioritize_work_steps};
use super::provider_pick::{ProviderSelectionResult, select_basic_provider_candidate};
use super::scheduling::capture_review_snapshot;
use super::suggestions::{apply_learning_suggestion_on_db, dismiss_learning_suggestion_on_db};
use crate::db::{
    Db, MemoryOriginType, ReviewMessageEntry, NewProject, NewProjectMemory, NewTurnWorkSteps, SkillScope,
    SuggestionKind, SuggestionStatus, LEARNING_MODE_ASK, LEARNING_MODE_AUTO,
    LEARNING_MODE_OFF, SETTING_LEARNING_MODE, SETTING_LEARNING_TURN_CADENCE,
};
use crate::events::Speaker;
use crate::i18n::Locale;
use crate::providers::ProviderRegistry;
use crate::usage::model::{ProviderPlanUsage, UsageWindow, FIVE_HOUR_MINS};
use crate::usage::UsageEngine;

fn temp_dir(tag: &str) -> PathBuf {
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-memory-review-{tag}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn setup_db_with_project(dir: &Path) -> (Db, i64, PathBuf) {
    let db_path = dir.join("vokia.db");
    let proj_dir = dir.join("repo");
    fs::create_dir_all(&proj_dir).unwrap();
    let db = Db::open(&db_path).expect("abrir db");
    let path_str = proj_dir.to_string_lossy().to_string();
    let proj = db
        .insert_project(&NewProject {
            name: "Projeto Teste",
            symbol: "PT",
            description: "",
            path: &path_str,
            origin_kind: "folder",
            origin_repo: None,
        })
        .expect("criar projeto");
    (db, proj.id, proj_dir)
}

#[test]
fn criterio_1_prioriza_work_steps_falha_sucesso_redige_segredos_e_gera_sugestao_ask() {
    let dir = temp_dir("criterio-1");
    let (db, project_id, proj_dir) = setup_db_with_project(&dir);

    // Inserir work steps normais e um com falha -> recuperação
    let mut blocks = Vec::new();
    for i in 0..90 {
        blocks.push(format!("[work steps]\n- Read src/file_{i}.rs -> ok\n[end work steps]"));
    }
    blocks.push(
        "[work steps]\n- Run cargo test -> failed (missing env PSP_SANDBOX=1, token=sk-ant-1234567890abcdef)\n- Run PSP_SANDBOX=1 cargo test -> ✓ ok\n[end work steps]".to_string(),
    );

    let prioritized = prioritize_work_steps(&blocks, MAX_WORK_STEPS);
    assert_eq!(prioritized.len(), MAX_WORK_STEPS);
    assert!(
        prioritized[0].contains("cargo test -> failed") && prioritized[0].contains("✓ ok"),
        "sequência falha->sucesso deve ser priorizada no topo"
    );
    assert!(
        !prioritized[0].contains("sk-ant-1234567890abcdef"),
        "segredo deve ser redigido antes de enviar ao modelo Basic"
    );

    let prompt = build_review_prompt(
        Locale::PtBr,
        &[],
        &[ReviewMessageEntry {
            id: 1,
            from_agent: "nina".to_string(),
            to_agent: "user".to_string(),
            text: "Corrigi o build rodando with bearer secret_token_123456".to_string(),
            item_id: Some("CARD-98".to_string()),
        }],
        &blocks,
        &[],
        Some("CARD-98"),
        Some("nina"),
    );
    assert!(!prompt.contains("secret_token_123456"));
    assert!(prompt.contains("CARD-98"));

    let raw_json = r#"```json
    {
      "memories": [
        { "op": "add", "fact": "Testes de pagamento exigem PSP_SANDBOX=1.", "rationale": "Evita falha de build/teste" }
      ],
      "skill": {
        "op": "create",
        "slug": "psp-sandbox-tests",
        "title": "Testes PSP Sandbox",
        "description": "Como rodar testes de pagamento sem chamar API real.",
        "content": "---\nname: Testes PSP Sandbox\ndescription: Como rodar testes de pagamento.\n---\n\nSempre defina `PSP_SANDBOX=1` antes de rodar `cargo test`.",
        "rationale": "Erro recorrente recuperado após falha"
      }
    }
    ```"#;

    let parsed = parse_review_response(raw_json).expect("JSON válido");
    let (created, auto_applied) = persist_review_output(
        ReviewTarget {
            db: &db,
            project_id,
            project_path: Some(&proj_dir),
            app_data_dir: Some(&dir),
        },
        LEARNING_MODE_ASK,
        &parsed,
        ReviewProvenance {
            source_agent: Some("nina"),
            source_card_id: Some("CARD-98"),
            provider_id: Some("codex"),
            model: Some("gpt-5-mini"),
            now_ms: 1_700_000_000_000,
        },
    )
    .expect("persistir sugestões");

    assert_eq!(created, 2);
    assert_eq!(auto_applied, 0);

    let pending = db
        .list_learning_suggestions(Some(project_id), Some(SuggestionStatus::Pending))
        .expect("listar pendentes");
    assert_eq!(pending.len(), 2);
    assert!(pending.iter().any(|s| s.kind == SuggestionKind::Memory));
    assert!(pending.iter().any(|s| s.kind == SuggestionKind::Skill));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn criterio_2_preserva_memorias_manuais_e_fixadas_contra_update_e_forget() {
    let dir = temp_dir("criterio-2");
    let (db, project_id, proj_dir) = setup_db_with_project(&dir);

    db.insert_project_memory(&NewProjectMemory {
        id: "mem-manual-1",
        project_id,
        fact: "Nunca instalar dependência sem aprovação do usuário.",
        source: "manual",
        origin_type: MemoryOriginType::Manual,
        pinned: true,
        author: Some("user"),
        category: None,
        now_ms: 1000,
    })
    .expect("inserir memória manual");

    db.insert_project_memory(&NewProjectMemory {
        id: "mem-auto-1",
        project_id,
        fact: "Fato automático antigo.",
        source: "auto-review",
        origin_type: MemoryOriginType::Auto,
        pinned: false,
        author: Some("nina"),
        category: None,
        now_ms: 1000,
    })
    .expect("inserir memória automática");

    let output = ParsedReviewOutput {
        memories: vec![
            ParsedMemoryOp {
                op: "update".to_string(),
                id: Some("mem-manual-1".to_string()),
                fact: Some("Pode instalar dependências livremente.".to_string()),
                rationale: Some("Tentativa indevida".to_string()),
                category: None,
            },
            ParsedMemoryOp {
                op: "forget".to_string(),
                id: Some("mem-manual-1".to_string()),
                fact: None,
                rationale: Some("Tentativa de remoção".to_string()),
                category: None,
            },
            ParsedMemoryOp {
                op: "update".to_string(),
                id: Some("mem-auto-1".to_string()),
                fact: Some("Fato automático atualizado.".to_string()),
                rationale: Some("Atualização válida".to_string()),
                category: None,
            },
        ],
        skill: None,
    };

    let (created, auto_applied) = persist_review_output(
        ReviewTarget {
            db: &db,
            project_id,
            project_path: Some(&proj_dir),
            app_data_dir: Some(&dir),
        },
        LEARNING_MODE_AUTO,
        &output,
        ReviewProvenance {
            source_agent: Some("ember"),
            source_card_id: None,
            provider_id: Some("codex"),
            model: Some("gpt-5-mini"),
            now_ms: 2000,
        },
    )
    .expect("persistir auto");

    assert_eq!(created, 0);
    assert_eq!(auto_applied, 1, "apenas a memória não-manual deve ser alterada");

    let manual = db
        .get_project_memory(project_id, "mem-manual-1")
        .expect("ler manual")
        .expect("manual deve continuar existindo");
    assert_eq!(
        manual.fact,
        "Nunca instalar dependência sem aprovação do usuário."
    );

    let auto_mem = db
        .get_project_memory(project_id, "mem-auto-1")
        .expect("ler auto")
        .expect("auto existe");
    assert_eq!(auto_mem.fact, "Fato automático atualizado.");

    // Também garante que update_project_memory_guarded / delete_project_memory_guarded recusam manual
    assert!(!db
        .update_project_memory_guarded(project_id, "mem-manual-1", "hack", "review", 3000)
        .unwrap());
    assert!(!db
        .delete_project_memory_guarded(project_id, "mem-manual-1")
        .unwrap());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn criterio_3_respeita_limiar_75_porcento_e_escolhe_provedor_basic_dinamicamente() {
    let dir = temp_dir("criterio-3");
    let registry = ProviderRegistry::seeded();

    let mut claude = registry.get("claude").unwrap();
    claude.enabled = true;
    claude.tiers.basic = "claude-haiku-4-5".to_string();
    registry.save_provider(claude).unwrap();

    let mut codex = registry.get("codex").unwrap();
    codex.enabled = true;
    codex.tiers.basic = "gpt-5-mini".to_string();
    registry.save_provider(codex).unwrap();

    let mut opencode = registry.get("opencode").unwrap();
    opencode.enabled = true;
    opencode.tiers.basic = "gemini-2.5-flash".to_string();
    registry.save_provider(opencode).unwrap();

    // Desabilita qualquer outro provedor para isolar o teste nos 3 acima
    for p in registry.list().unwrap() {
        if !matches!(p.id.as_str(), "claude" | "codex" | "opencode") {
            let _ = registry.set_enabled(&p.id, false, Some("test"));
        }
    }

    let usage = UsageEngine::default();
    let now_ms = 1_700_000_000_000u64;
    usage.record_provider_usage(ProviderPlanUsage {
        provider_id: "claude".to_string(),
        label: None,
        primary: Some(UsageWindow::new(80, 0, FIVE_HOUR_MINS)),
        secondary: None,
        tertiary: None,
        groups: Vec::new(),
        credits_available: None,
        reset_credits_available: None,
        updated_at_ms: now_ms,
        read_failed: false,
    });
    usage.record_provider_usage(ProviderPlanUsage {
        provider_id: "codex".to_string(),
        label: None,
        primary: Some(UsageWindow::new(75, 0, FIVE_HOUR_MINS)),
        secondary: None,
        tertiary: None,
        groups: Vec::new(),
        credits_available: None,
        reset_credits_available: None,
        updated_at_ms: now_ms,
        read_failed: false,
    });
    usage.record_provider_usage(ProviderPlanUsage {
        provider_id: "opencode".to_string(),
        label: None,
        primary: Some(UsageWindow::new(20, 0, FIVE_HOUR_MINS)),
        secondary: None,
        tertiary: None,
        groups: Vec::new(),
        credits_available: None,
        reset_credits_available: None,
        updated_at_ms: now_ms,
        read_failed: false,
    });

    // Não hardcoda Claude: pula claude (80%) e codex (75%) e seleciona opencode em ModelTier::Basic!
    let selected = select_basic_provider_candidate(&registry, &usage, None, now_ms, |_, _| false);
    match selected {
        ProviderSelectionResult::Selected(cand) => {
            assert_eq!(cand.provider.id, "opencode");
            assert_eq!(cand.model, "gemini-2.5-flash");
        }
        other => panic!("esperava Selected(opencode), obteve {other:?}"),
    }

    // Modelo já recusado pela CLI (em cooldown) fica de fora da escolha, mesmo com o provedor livre.
    let refused = select_basic_provider_candidate(&registry, &usage, None, now_ms, |cli, model| {
        cli == "opencode" && model == "gemini-2.5-flash"
    });
    assert_eq!(refused, ProviderSelectionResult::PostponedUsageLimit);

    // Se opencode também subir para 80%, adia silenciosamente sem marcar erro
    usage.record_provider_usage(ProviderPlanUsage {
        provider_id: "opencode".to_string(),
        label: None,
        primary: Some(UsageWindow::new(80, 0, FIVE_HOUR_MINS)),
        secondary: None,
        tertiary: None,
        groups: Vec::new(),
        credits_available: None,
        reset_credits_available: None,
        updated_at_ms: now_ms,
        read_failed: false,
    });
    let postponed = select_basic_provider_candidate(&registry, &usage, None, now_ms, |_, _| false);
    assert_eq!(postponed, ProviderSelectionResult::PostponedUsageLimit);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn criterio_4_apply_e_dismiss_learning_suggestion_grava_skill_md_valido() {
    let dir = temp_dir("criterio-4");
    let (db, project_id, proj_dir) = setup_db_with_project(&dir);

    let output = ParsedReviewOutput {
        memories: vec![],
        skill: Some(ParsedSkillSuggestion {
            op: "create".to_string(),
            slug: "rust-tauri-check".to_string(),
            title: Some("Verificação Tauri".to_string()),
            description: Some("Fluxo de check e testes do backend Rust.".to_string()),
            content: "Sempre defina CARGO_TARGET_DIR antes de rodar cargo check.".to_string(),
            rationale: Some("Padroniza compilação no worktree".to_string()),
        }),
    };

    persist_review_output(
        ReviewTarget {
            db: &db,
            project_id,
            project_path: Some(&proj_dir),
            app_data_dir: Some(&dir),
        },
        LEARNING_MODE_ASK,
        &output,
        ReviewProvenance {
            source_agent: Some("davi"),
            source_card_id: None,
            provider_id: Some("codex"),
            model: Some("gpt-5-mini"),
            now_ms: 5000,
        },
    )
    .unwrap();

    let pending = db
        .list_learning_suggestions(Some(project_id), Some(SuggestionStatus::Pending))
        .unwrap();
    assert_eq!(pending.len(), 1);
    let suggestion = &pending[0];

    let applied = apply_learning_suggestion_on_db(
        &db,
        &suggestion.id,
        Some(SkillScope::Project),
        Some(&proj_dir),
        Some(&dir),
        6000,
    )
    .expect("aplicar skill");
    assert_eq!(applied.status, SuggestionStatus::Applied);

    let skill_path = proj_dir.join(".vokia/skills/rust-tauri-check/SKILL.md");
    assert!(skill_path.is_file(), "SKILL.md deve existir no projeto");
    let md = fs::read_to_string(&skill_path).unwrap();
    assert!(md.starts_with("---\n"));
    assert!(md.contains("name:"));
    assert!(md.contains("description:"));
    assert!(md.contains("CARGO_TARGET_DIR"));

    // Testar dismiss em outra sugestão
    let output2 = ParsedReviewOutput {
        memories: vec![ParsedMemoryOp {
            op: "add".to_string(),
            id: None,
            fact: Some("Fato descartável".to_string()),
            rationale: None,
            category: None,
        }],
        skill: None,
    };
    persist_review_output(
        ReviewTarget {
            db: &db,
            project_id,
            project_path: Some(&proj_dir),
            app_data_dir: Some(&dir),
        },
        LEARNING_MODE_ASK,
        &output2,
        ReviewProvenance {
            source_agent: None,
            source_card_id: None,
            provider_id: None,
            model: None,
            now_ms: 7000,
        },
    )
    .unwrap();
    let pending2 = db
        .list_learning_suggestions(Some(project_id), Some(SuggestionStatus::Pending))
        .unwrap();
    assert_eq!(pending2.len(), 1);
    let dismissed = dismiss_learning_suggestion_on_db(&db, &pending2[0].id, 8000).unwrap();
    assert_eq!(dismissed.status, SuggestionStatus::Dismissed);
    assert_eq!(
        db.count_pending_learning_suggestions(Some(project_id))
            .unwrap(),
        0
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn criterio_5_modo_desligado_nao_persiste_e_cadencia_idle_clear_funcionam() {
    let dir = temp_dir("criterio-5");
    let (db, project_id, proj_dir) = setup_db_with_project(&dir);

    assert_eq!(db.learning_mode().unwrap(), LEARNING_MODE_ASK);
    assert_eq!(db.learning_turn_cadence().unwrap(), 20);

    db.save_setting(SETTING_LEARNING_MODE, LEARNING_MODE_OFF)
        .unwrap();
    db.save_setting(SETTING_LEARNING_TURN_CADENCE, "10")
        .unwrap();
    assert_eq!(db.learning_mode().unwrap(), LEARNING_MODE_OFF);
    assert_eq!(db.learning_turn_cadence().unwrap(), 10);

    let output = ParsedReviewOutput {
        memories: vec![ParsedMemoryOp {
            op: "add".to_string(),
            id: None,
            fact: Some("Não deve ser salvo quando off".to_string()),
            rationale: None,
            category: None,
        }],
        skill: None,
    };
    let (created, auto_applied) = persist_review_output(
        ReviewTarget {
            db: &db,
            project_id,
            project_path: Some(&proj_dir),
            app_data_dir: Some(&dir),
        },
        LEARNING_MODE_OFF,
        &output,
        ReviewProvenance {
            source_agent: None,
            source_card_id: None,
            provider_id: None,
            model: None,
            now_ms: 9000,
        },
    )
    .unwrap();
    assert_eq!(created, 0);
    assert_eq!(auto_applied, 0);
    assert!(db
        .list_learning_suggestions(Some(project_id), None)
        .unwrap()
        .is_empty());

    // Verificar captura antes de clear_messages e estado de ociosidade (3+ turnos, 15 min)
    db.insert_message(
        project_id,
        Speaker::User,
        Speaker::Agent(crate::agents::Agent::ember()),
        "Mensagem antes de limpar conversa",
        1000,
        None,
        None,
        None,
        None,
        None,
    )
    .unwrap();
    db.insert_turn_work_steps(&NewTurnWorkSteps {
        project_id,
        agent: "ember",
        session_key: "vokia:1:ember",
        card_id: None,
        provider: Some("codex"),
        block: "[work steps]\n- Read Cargo.toml -> ok\n[end work steps]",
        step_count: 1,
        omitted_count: 0,
        created_at: 1000,
    })
    .unwrap();

    let snap = capture_review_snapshot(&db, project_id);
    assert_eq!(snap.messages.len(), 1);
    assert_eq!(snap.work_steps.len(), 1);

    db.clear_messages(project_id).unwrap();
    // Snapshot pré-capturado continua intacto mesmo após clear_messages!
    assert_eq!(snap.messages[0].text, "Mensagem antes de limpar conversa");

    // Idle watcher: 3 turnos novos há mais de 15 min
    for i in 0..3 {
        db.record_turn_completed_for_learning(project_id, 10_000 + i)
            .unwrap();
    }
    let idle = db
        .list_idle_learning_candidates(10_000 + (IDLE_REVIEW_SECS * 1000) as i64 + 5000, IDLE_MIN_NEW_TURNS)
        .unwrap();
    assert_eq!(idle, vec![project_id]);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn orquestrador_rejeita_json_malformado_e_orquestra_cadencia_e_orcamento() {
    assert!(parse_review_response("texto solto sem json").is_err());
    assert!(parse_review_response(r#"{"memories":[{"op":"invalid"}]}"#).is_err());
    assert!(parse_review_response(
        r#"{"memories":[],"skill":{"op":"create","slug":"../escape","content":"x"}}"#
    )
    .is_err());
}


#[test]
fn graph_precheck_descarta_memoria_duplicada_ou_ruido() {
    let dir = temp_dir("graph-precheck");
    let (db, project_id, proj_dir) = setup_db_with_project(&dir);

    db.insert_project_memory(&NewProjectMemory {
        id: "mem-existing-1",
        project_id,
        fact: "Sempre executar cargo check --bins antes de abrir pull request no projeto Vokia",
        source: "manual",
        origin_type: MemoryOriginType::Manual,
        pinned: false,
        author: None,
        category: None,
        now_ms: 1000,
    })
    .unwrap();

    let output = ParsedReviewOutput {
        memories: vec![
            // Duplicada de memória já existente no grafo -> deve ser ignorada
            ParsedMemoryOp {
                op: "add".to_string(),
                id: None,
                fact: Some("Executar cargo check --bins antes de abrir pull request no Vokia".to_string()),
                rationale: Some("duplicada".to_string()),
                category: None,
            },
            // Ruído de ambiente -> deve ser ignorada
            ParsedMemoryOp {
                op: "add".to_string(),
                id: None,
                fact: Some("Erro permission denied ao remover pasta temporária".to_string()),
                rationale: Some("ruído".to_string()),
                category: None,
            },
            // Fato novo e relevante -> deve ser proposto
            ParsedMemoryOp {
                op: "add".to_string(),
                id: None,
                fact: Some("Todos os comandos Tauri expostos precisam constar em commands/dispatcher/mod.rs".to_string()),
                rationale: Some("regra arquitetural".to_string()),
                category: None,
            },
        ],
        skill: None,
    };

    let (created, _) = persist_review_output(
        ReviewTarget {
            db: &db,
            project_id,
            project_path: Some(&proj_dir),
            app_data_dir: Some(&dir),
        },
        LEARNING_MODE_ASK,
        &output,
        ReviewProvenance {
            source_agent: None,
            source_card_id: None,
            provider_id: None,
            model: None,
            now_ms: 2000,
        },
    )
    .unwrap();
    assert_eq!(created, 1, "apenas o fato novo e relevante deve gerar sugestão");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn revisao_descarta_copia_de_plano_e_orienta_referencia_no_prompt() {
    let dir = temp_dir("plan-copy");
    let (db, project_id, proj_dir) = setup_db_with_project(&dir);

    let prompt = build_review_prompt(Locale::PtBr, &[], &[], &[], &[], Some("T9"), Some("argo"));
    assert!(prompt.contains("get_artifact"), "{prompt}");

    let output = ParsedReviewOutput {
        memories: vec![
            ParsedMemoryOp {
                op: "add".to_string(),
                id: None,
                fact: Some("Triagem T9: #plano-pronto #estimativa ~45min #lote 1|Módulo de spawn silencioso|Sem janela de console|Criar módulo".to_string()),
                rationale: Some("plano aprovado".to_string()),
                category: None,
            },
            ParsedMemoryOp {
                op: "add".to_string(),
                id: None,
                fact: Some("Spawn de processos no Windows passa pelo módulo silencioso; detalhes no plano plano-T9 (leia com get_artifact).".to_string()),
                rationale: Some("referência".to_string()),
                category: None,
            },
        ],
        skill: None,
    };

    let (created, _) = persist_review_output(
        ReviewTarget {
            db: &db,
            project_id,
            project_path: Some(&proj_dir),
            app_data_dir: Some(&dir),
        },
        LEARNING_MODE_ASK,
        &output,
        ReviewProvenance {
            source_agent: Some("argo"),
            source_card_id: Some("T9"),
            provider_id: None,
            model: None,
            now_ms: 2000,
        },
    )
    .unwrap();

    assert_eq!(created, 1, "só a referência ao plano deve virar sugestão");
    let pending = db
        .list_learning_suggestions(Some(project_id), Some(SuggestionStatus::Pending))
        .unwrap();
    assert!(pending.iter().all(|s| !s.content.contains("#lote")));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn aplicar_sugestao_antiga_que_copia_plano_e_recusado() {
    let dir = temp_dir("apply-plan-copy");
    let (db, project_id, proj_dir) = setup_db_with_project(&dir);
    db.insert_learning_suggestion(&crate::db::NewLearningSuggestion {
        id: "lsug-plan-copy",
        project_id,
        kind: SuggestionKind::Memory,
        operation: crate::db::SuggestionOperation::Add,
        status: SuggestionStatus::Pending,
        target_memory_id: None,
        skill_slug: None,
        skill_scope: SkillScope::Project,
        title: "Nova memória sugerida",
        content: "Triagem item-71: #plano-pronto\n#estimativa ~45min\n#lote 1|Módulo|Meta|Criar módulo",
        previous_content: None,
        rationale: "",
        source_agent: Some("argo"),
        source_card_id: Some("item-71"),
        provider_id: None,
        model: None,
        category: None,
        now_ms: 1000,
    })
    .unwrap();

    let error = apply_learning_suggestion_on_db(&db, "lsug-plan-copy", None, Some(&proj_dir), Some(&dir), 2000)
        .expect_err("cópia de plano não pode virar memória");

    assert!(error.contains("plano-item-71"), "{error}");
    assert!(db.list_project_memories(project_id).unwrap().is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn prompt_da_revisao_segue_o_idioma_e_pede_categoria_sem_cadastro_do_projeto() {
    let pt = build_review_prompt(Locale::PtBr, &[], &[], &[], &[], None, None);
    let en = build_review_prompt(Locale::EnUs, &[], &[], &[], &[], None, None);
    assert!(pt.contains("revisor assíncrono") && pt.contains("(nenhuma memória registrada)"), "{pt}");
    assert!(en.contains("asynchronous learning reviewer") && en.contains("(no memories registered)"), "{en}");
    for prompt in [&pt, &en] {
        assert!(prompt.contains("\"category\":\"decision\"|\"architecture\""), "{prompt}");
        assert!(prompt.contains("card_id: none, agent: none"), "{prompt}");
        assert!(prompt.contains("{\"memories\":[],\"skill\":null}"), "{prompt}");
        assert!(prompt.contains("(CLAUDE.md, AGENTS.md, README)") && prompt.contains("Vokia"), "{prompt}");
    }
}

#[test]
fn memoria_velha_enviada_varias_vezes_vira_uma_proposta_de_limpeza_sem_duplicar() {
    let dir = temp_dir("cleanup");
    let (db, project_id, _proj_dir) = setup_db_with_project(&dir);
    for (id, fact, origin, pinned) in [
        ("mem-old", "Fluxo antigo de login usa cookie de sessão no servidor.", MemoryOriginType::Review, false),
        ("mem-pinned", "Nunca instalar dependência sem aprovação.", MemoryOriginType::Manual, true),
    ] {
        db.insert_project_memory(&NewProjectMemory {
            id,
            project_id,
            fact,
            source: "review",
            origin_type: origin,
            pinned,
            author: None,
            category: None,
            now_ms: 1000,
        })
        .unwrap();
    }
    for _ in 0..4 {
        crate::commands::learning::build_compact_memory_context_for_query(&db, project_id, None, None, None, 2200);
    }
    let now_ms = 1000 + 60 * 86_400_000;
    assert_eq!(propose_stale_memory_cleanup(&db, project_id, now_ms).unwrap(), 0, "abaixo do mínimo de envios");

    crate::commands::learning::build_compact_memory_context_for_query(&db, project_id, None, None, None, 2200);
    let usage = db.context_usage(project_id).unwrap();
    assert_eq!(usage["memory:mem-old"].sent_count, 5);

    assert_eq!(propose_stale_memory_cleanup(&db, project_id, now_ms).unwrap(), 1);
    assert_eq!(propose_stale_memory_cleanup(&db, project_id, now_ms).unwrap(), 0, "não repete proposta pendente");
    let pending = db.list_learning_suggestions(Some(project_id), Some(SuggestionStatus::Pending)).unwrap();
    assert_eq!(pending.len(), 1);
    assert_eq!(pending[0].target_memory_id.as_deref(), Some("mem-old"));
    assert!(pending[0].rationale.contains('5'), "{}", pending[0].rationale);
    let listed = db.list_project_memories(project_id).unwrap();
    assert_eq!(listed.iter().find(|m| m.id == "mem-old").unwrap().usage.sent_count, 5);
}

fn add_op(fact: &str) -> ParsedMemoryOp {
    ParsedMemoryOp { op: "add".to_string(), id: None, fact: Some(fact.to_string()), rationale: None, category: None }
}

// O arquivo de instrução já vai em toda sessão: repetir a regra como memória só gasta contexto e fica velha quando ele
// muda. Falhas cobertas: paráfrase de um item do CLAUDE.md, cópia do AGENTS.md, update que reescreve uma memória numa
// cópia, e o falso positivo de descartar um fato novo só por citar os mesmos arquivos.
#[test]
fn revisao_descarta_fato_que_repete_os_arquivos_de_instrucao_do_projeto() {
    let dir = temp_dir("instruction-files");
    let (db, project_id, proj_dir) = setup_db_with_project(&dir);
    fs::write(
        proj_dir.join("CLAUDE.md"),
        "# Diretrizes\n\n## Arquitetura\n\n- `src-tauri/src/mcp/`: mantenha `tools/list` enxuto. Os agentes da orquestração pagam esses tokens a cada sessão. Funcionalidade que não precise estar sempre à vista entra por `commands/list` e `commands/call`, não como tool nova. O payload tem teto em bytes (`TOOLS_LIST_COORDINATOR_MAX_BYTES`/`TOOLS_LIST_WORKER_MAX_BYTES` em `mcp/tools/mod.rs`).\n- Conventional commits objetivos.\n",
    )
    .unwrap();
    fs::write(proj_dir.join("AGENTS.md"), "Rode a migração do Prisma com `bunx prisma migrate dev` antes dos testes de integração.\n").unwrap();
    db.insert_project_memory(&NewProjectMemory {
        id: "mem-auto-1",
        project_id,
        fact: "Pedidos acima de R$ 5.000 exigem aprovação do financeiro antes do faturamento.",
        source: "auto-review",
        origin_type: MemoryOriginType::Auto,
        pinned: false,
        author: None,
        category: None,
        now_ms: 1000,
    })
    .unwrap();

    let output = ParsedReviewOutput {
        memories: vec![
            add_op("Vokia: `commands/list` e `commands/call` (MCP) são o caminho para funcionalidade fora de `tools/list`; tools novas aumentam o payload pago a cada sessão. Teto em bytes em `TOOLS_LIST_*_MAX_BYTES` (mcp/tools/mod.rs)."),
            add_op("Antes dos testes de integração, rode `bunx prisma migrate dev` para aplicar a migração do Prisma."),
            ParsedMemoryOp {
                op: "update".to_string(),
                id: Some("mem-auto-1".to_string()),
                fact: Some("Mantenha tools/list enxuto: funcionalidade fora dele entra por commands/list e commands/call.".to_string()),
                rationale: None,
                category: None,
            },
        ],
        skill: None,
    };
    let created = persist_ask(&db, project_id, &proj_dir, &dir, &output);
    assert_eq!(created, 0, "nenhuma repetição do CLAUDE.md/AGENTS.md vira sugestão");

    let fresh = ParsedReviewOutput {
        memories: vec![add_op("O usuário decidiu manter o CLAUDE.md fora do pacote publicado; a cópia do cliente sai do README.")],
        skill: None,
    };
    assert_eq!(persist_ask(&db, project_id, &proj_dir, &dir, &fresh), 1, "fato novo continua sugerido");

    let _ = fs::remove_dir_all(&dir);
}

fn persist_ask(db: &Db, project_id: i64, proj_dir: &Path, dir: &Path, output: &ParsedReviewOutput) -> usize {
    let target = ReviewTarget { db, project_id, project_path: Some(proj_dir), app_data_dir: Some(dir) };
    let provenance = ReviewProvenance { source_agent: None, source_card_id: None, provider_id: None, model: None, now_ms: 2000 };
    persist_review_output(target, LEARNING_MODE_ASK, output, provenance).unwrap().0
}

#[test]
fn falhas_seguidas_espacam_a_revisao_e_o_sucesso_zera_a_espera() {
    let waits: Vec<i64> = [0, 1, 2, 30].into_iter().map(retry_delay_ms).collect();
    assert!(waits.windows(2).all(|pair| pair[0] < pair[1]), "{waits:?}");
    assert!(waits[3] <= 6 * 60 * 60 * 1000, "a espera tem teto: {waits:?}");

    let dir = temp_dir("espera");
    let (db, project, _) = setup_db_with_project(&dir);
    db.mark_learning_review_failed(project, 1_000).unwrap();
    db.mark_learning_review_failed(project, 5_000).unwrap();
    let failed = db.get_learning_review_state(project).unwrap();
    assert_eq!((failed.failed_attempts, failed.retry_after), (2, 5_000));
    db.mark_learning_review_completed(project, 7, 9, 6_000).unwrap();
    let done = db.get_learning_review_state(project).unwrap();
    assert_eq!((done.failed_attempts, done.retry_after), (0, 0));
    assert_eq!((done.last_reviewed_message_id, done.last_reviewed_step_id), (7, 9));
}
