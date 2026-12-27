use super::super::project_instructions::{
    global_instructions_for_provider, GlobalInstructionsEnv, GLOBAL_INSTRUCTION_FILE_MAX_CHARS, ROOT_INSTRUCTIONS_MAX_CHARS,
};
use super::*;
use crate::providers::ProviderProtocol;

const ROOT_INSTRUCTIONS_LABEL: &str = "Instruções da raiz do projeto";
const TRUNCATED_MARK: &str = "[incompleto:";

#[test]
fn tok2_ember_recebe_identidade_sem_bloco_da_arvore() {
    let project = Project {
        id: 1,
        name: "Vokia".to_string(),
        selected: true,
        created_at: 0,
        symbol: "folder".to_string(),
        color: Some("amber".to_string()),
        description: "Orquestrador de agentes".to_string(),
        path: "C:/projetos/Vokia".to_string(),
        pinned: true,
        origin_kind: ORIGIN_GITHUB.to_string(),
        origin_repo: Some("org/vokia".to_string()),
        last_activity_at: None,
        setup_command: None,
        teardown_command: None,
        worktree_copy_paths: None,
        worktree_cache_node: false,
        worktree_cache_rust: false,
        verification_commands: None,
        verification_max_attempts: 3,
    };
    let ember = project_context_without_tree(&project);

    assert!(ember.contains("Vokia"));
    assert!(ember.contains("Orquestrador de agentes"));
    assert!(ember.contains("org/vokia"));
    assert!(!ember.contains("Estrutura da pasta do projeto"));
}

#[test]
fn tok2_arvore_respeita_profundidade_limite_de_entradas_e_soma_omissoes() {
    let mut entries: Vec<String> = (0..75).map(|index| format!("arquivo-{index:02}.txt")).collect();
    entries.push("desktop/src/App.vue".to_string());
    let block = project_tree_block(&FolderTree {
        entries,
        omitted: 3,
        omitted_is_lower_bound: false,
    });
    let lines: Vec<_> = block.lines().collect();

    assert!(lines[0].contains("até 2 níveis"));
    assert_eq!(lines.iter().filter(|line| line.starts_with("arquivo-")).count(), 60);
    assert!(!block.contains("desktop/src/App.vue"));
    assert!(block.contains("… e mais 19 entradas não listadas."));
}

#[test]
fn tok2_arvore_respeita_orcamento_total_de_1800_caracteres() {
    let entries: Vec<String> = (0..70)
        .map(|index| format!("diretorio-com-nome-longo-subdiretorio-{index:02}.txt"))
        .collect();
    let block = project_tree_block(&FolderTree {
        entries,
        omitted: 0,
        omitted_is_lower_bound: false,
    });

    assert!(block.chars().count() <= PROMPT_TREE_MAX_CHARS);
}

fn scratch_dir(name: &str) -> PathBuf {
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-tree-cache-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn tok4_scan_structure_reaproveita_arvore_dentro_do_ttl() {
    let dir = scratch_dir("hit");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), "a").unwrap();

    let first = tauri::async_runtime::block_on(scan_structure(&dir)).expect("primeira leitura");
    std::fs::write(dir.join("b.txt"), "b").unwrap();
    let second = tauri::async_runtime::block_on(scan_structure(&dir)).expect("leitura em cache");

    assert_eq!(first.entries, vec!["a.txt".to_string()]);
    assert_eq!(second.entries, first.entries);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tok4_scan_structure_rele_a_pasta_depois_do_ttl() {
    let dir = scratch_dir("expired");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    let first = tauri::async_runtime::block_on(scan_structure(&dir)).expect("primeira leitura");
    std::fs::write(dir.join("b.txt"), "b").unwrap();

    let expired = Instant::now()
        .checked_sub(TREE_CACHE_TTL + Duration::from_secs(1))
        .expect("relógio monotônico com mais de 31s");
    tree_cache().lock().unwrap().insert(dir.clone(), (expired, first));
    let refreshed = tauri::async_runtime::block_on(scan_structure(&dir)).expect("nova leitura");

    assert_eq!(refreshed.entries, vec!["a.txt".to_string(), "b.txt".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tok4_scan_structure_nao_guarda_erro_no_cache() {
    let dir = scratch_dir("error");

    assert!(tauri::async_runtime::block_on(scan_structure(&dir)).is_none());
    assert!(cached_tree(&dir).is_none());

    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.txt"), "a").unwrap();
    let recovered = tauri::async_runtime::block_on(scan_structure(&dir)).expect("leitura após criar a pasta");
    assert_eq!(recovered.entries, vec!["a.txt".to_string()]);
    let _ = std::fs::remove_dir_all(&dir);
}

fn project_at(dir: &std::path::Path) -> Project {
    Project {
        id: 1,
        name: "Vokia".to_string(),
        selected: true,
        created_at: 0,
        symbol: "folder".to_string(),
        color: None,
        description: String::new(),
        path: dir.to_string_lossy().into_owned(),
        pinned: false,
        origin_kind: "folder".to_string(),
        origin_repo: None,
        last_activity_at: None,
        setup_command: None,
        teardown_command: None,
        worktree_copy_paths: None,
        worktree_cache_node: false,
        worktree_cache_rust: false,
        verification_commands: None,
        verification_max_attempts: 3,
    }
}

fn instructions_dir(name: &str, files: &[(&str, &str)]) -> std::path::PathBuf {
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-root-instructions-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (file, text) in files {
        std::fs::write(dir.join(file), text).unwrap();
    }
    dir
}

#[test]
fn instrucoes_da_raiz_entram_no_contexto_de_quem_trabalha_mas_nao_no_do_ember() {
    let dir = instructions_dir("ambos", &[("CLAUDE.md", "Regra do Claude"), ("AGENTS.md", "Regra dos agentes")]);
    let project = project_at(&dir);

    let worker = project_context(&project, None, Locale::PtBr);
    let ember = project_context_without_tree(&project);

    assert!(worker.contains("CLAUDE.md") && worker.contains("Regra do Claude"));
    assert!(worker.contains("AGENTS.md") && worker.contains("Regra dos agentes"));
    assert!(!ember.contains("Regra do Claude"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn instrucoes_acima_do_teto_entram_cortadas_e_marcadas() {
    let long = "x".repeat(ROOT_INSTRUCTIONS_MAX_CHARS + 500);
    let dir = instructions_dir("longo", &[("CLAUDE.md", &long)]);

    let context = project_context(&project_at(&dir), None, Locale::PtBr);

    assert!(context.contains(TRUNCATED_MARK));
    assert!(context.contains(&"x".repeat(ROOT_INSTRUCTIONS_MAX_CHARS)));
    assert!(!context.contains(&"x".repeat(ROOT_INSTRUCTIONS_MAX_CHARS + 1)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sem_arquivo_ou_com_arquivo_vazio_nao_ha_secao_de_instrucoes() {
    let empty = instructions_dir("vazio", &[("CLAUDE.md", "  \n")]);
    let none = instructions_dir("nenhum", &[]);

    for dir in [&empty, &none] {
        assert!(!project_context(&project_at(dir), None, Locale::PtBr).contains(ROOT_INSTRUCTIONS_LABEL));
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn temp_global_dir(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-global-instr-{label}-{nanos}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn global_instructions_carrega_claude_config_dir_e_rules_ordenadas() {
    let root = temp_global_dir("claude-rules");
    let home = root.join("home");
    let custom_claude = root.join("custom-claude");
    std::fs::create_dir_all(home.join(".claude")).unwrap();
    std::fs::create_dir_all(custom_claude.join("rules")).unwrap();
    std::fs::write(home.join(".claude/CLAUDE.md"), "home-ignored").unwrap();
    std::fs::write(custom_claude.join("CLAUDE.md"), "claude-base").unwrap();
    std::fs::write(custom_claude.join("rules/02-second.md"), "rule-two").unwrap();
    std::fs::write(custom_claude.join("rules/01-first.md"), "rule-one").unwrap();
    std::fs::write(custom_claude.join("rules/notes.txt"), "ignored-txt").unwrap();

    let env = GlobalInstructionsEnv {
        claude_config_dir: Some(custom_claude),
        codex_home: None,
        xdg_config_home: None,
    };

    let result = global_instructions_for_provider(
        Some(&home),
        &env,
        ProviderProtocol::ClaudeLive,
        "claude",
        Locale::PtBr,
    )
    .expect("deveria carregar instruções do CLAUDE_CONFIG_DIR");

    assert!(!result.contains("home-ignored"));
    assert!(!result.contains("ignored-txt"));
    let base_pos = result.find("claude-base").unwrap();
    let first_pos = result.find("rule-one").unwrap();
    let second_pos = result.find("rule-two").unwrap();
    assert!(base_pos < first_pos && first_pos < second_pos);

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn global_instructions_carrega_codex_home_e_opencode_xdg() {
    let root = temp_global_dir("codex-opencode");
    let home = root.join("home");
    let codex_home = root.join("codex-home");
    let xdg_home = root.join("xdg");
    std::fs::create_dir_all(&home).unwrap();
    std::fs::create_dir_all(&codex_home).unwrap();
    std::fs::create_dir_all(xdg_home.join("opencode")).unwrap();
    std::fs::write(codex_home.join("AGENTS.md"), "codex-rules").unwrap();
    std::fs::write(xdg_home.join("opencode/AGENTS.md"), "opencode-rules").unwrap();

    let env = GlobalInstructionsEnv {
        claude_config_dir: None,
        codex_home: Some(codex_home),
        xdg_config_home: Some(xdg_home),
    };

    let codex = global_instructions_for_provider(
        Some(&home),
        &env,
        ProviderProtocol::CodexAppServer,
        "codex",
        Locale::PtBr,
    )
    .unwrap();
    assert!(codex.contains("codex-rules"));
    assert!(!codex.contains("opencode-rules"));

    let opencode = global_instructions_for_provider(
        Some(&home),
        &env,
        ProviderProtocol::Acp,
        "opencode",
        Locale::PtBr,
    )
    .unwrap();
    assert!(opencode.contains("opencode-rules"));
    assert!(!opencode.contains("codex-rules"));

    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn global_instructions_deduplica_conteudo_trunca_utf8_e_ignora_ausentes() {
    let root = temp_global_dir("dedup-utf8");
    let home = root.join("home");
    std::fs::create_dir_all(home.join(".claude/rules")).unwrap();
    std::fs::create_dir_all(home.join(".codex")).unwrap();

    let utf8_long = "á".repeat(GLOBAL_INSTRUCTION_FILE_MAX_CHARS + 50);
    std::fs::write(home.join(".claude/CLAUDE.md"), &utf8_long).unwrap();
    std::fs::write(home.join(".claude/rules/01.md"), "   \n\t ").unwrap();
    std::fs::write(home.join(".codex/AGENTS.md"), &utf8_long).unwrap();

    let env = GlobalInstructionsEnv {
        claude_config_dir: None,
        codex_home: None,
        xdg_config_home: None,
    };

    let result = global_instructions_for_provider(
        Some(&home),
        &env,
        ProviderProtocol::CodexJsonl,
        "codex",
        Locale::PtBr,
    )
    .unwrap();
    assert!(result.contains(TRUNCATED_MARK));
    // Conteúdo idêntico em ~/.codex/AGENTS.md é deduplicado.
    assert_eq!(result.matches(TRUNCATED_MARK).count(), 1);

    let empty_root = temp_global_dir("empty");
    assert!(global_instructions_for_provider(
        Some(&empty_root),
        &env,
        ProviderProtocol::GenericCli,
        "generic",
        Locale::PtBr,
    )
    .is_none());

    let _ = std::fs::remove_dir_all(&root);
    let _ = std::fs::remove_dir_all(&empty_root);
}
