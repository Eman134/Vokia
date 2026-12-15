use serde_json::json;

use super::labels::{label_for_antigravity_step, label_for_codex_item, label_for_command, label_for_command_with_home, label_for_opencode_event, label_for_tool};
use super::sanitize::{ELLIPSIS, MAX_ARG_CHARS, shorten_home, truncate_arg};
use super::secrets::redact_secrets;

#[test]
fn tool_shell_do_vokia_rotula_o_primeiro_comando_e_conta_o_resto_do_lote() {
    let batch = json!({ "commands": ["git status --short", "cargo test --quiet", "rg foo src"] });
    assert_eq!(
        label_for_tool("mcp__vokia__shell", &batch).as_deref(),
        Some("Verificando git (+2)")
    );
    let single = json!({ "commands": ["git status"] });
    assert_eq!(label_for_tool("mcp__vokia__shell", &single).as_deref(), Some("Verificando git"));
}

#[test]
fn bash_wrapper_com_cd_e_rg_vira_buscando_texto_nos_arquivos() {
    let label = label_for_command(r#"bash -lc "cd desktop && rg rate_limit src/""#);
    assert_eq!(label.as_deref(), Some("Buscando texto nos arquivos"));
}

#[test]
fn sh_wrapper_com_env_e_git_status_vira_verificando_git() {
    let label = label_for_command(r#"sh -c 'export FOO=1 && cd app && git status'"#);
    assert_eq!(label.as_deref(), Some("Verificando git"));
}

#[test]
fn pwsh_e_powershell_wrappers_com_cmdlets_windows() {
    let read = label_for_command(
        r#"pwsh -NoProfile -Command "Set-Location desktop; Get-Content C:\Users\Kayke\Vokia\src\providers.rs""#,
    );
    assert_eq!(read.as_deref(), Some("Lendo providers.rs"));

    let search = label_for_command(
        r#"powershell -Command "Select-String -Pattern 'rate_limit' -Path desktop/src""#,
    );
    assert_eq!(search.as_deref(), Some("Buscando texto nos arquivos"));

    let list = label_for_command_with_home(
        r#"pwsh -c "Get-ChildItem -Path C:\Users\Kayke\Vokia\src""#,
        Some(r"C:\Users\Kayke"),
    );
    assert_eq!(list.as_deref(), Some("Listando ~/Vokia/src"));
}

#[test]
fn cmd_wrapper_com_cd_e_cargo_test() {
    let label = label_for_command(r#"cmd /c "cd desktop && cargo test --quiet""#);
    assert_eq!(label.as_deref(), Some("Rodando testes (cargo)"));
}

#[test]
fn caminho_absoluto_windows_na_leitura_mostra_apenas_nome_do_arquivo() {
    let label = label_for_tool(
        "Read",
        &json!({ "file_path": r"C:\Users\Kayke\Documents\Projetos\Vokia\desktop\src-tauri\src\providers.rs" }),
    );
    assert_eq!(label.as_deref(), Some("Lendo providers.rs"));
}

#[test]
fn encurta_diretorio_home_para_til_em_windows_e_posix() {
    assert_eq!(
        shorten_home(r"C:\Users\Kayke\Documents\Vokia", Some(r"C:\Users\Kayke")),
        "~/Documents/Vokia"
    );
    assert_eq!(shorten_home(r"C:\Users\Kayke", Some(r"C:\Users\Kayke")), "~");
    assert_eq!(
        shorten_home("/home/alice/projetos/vokia", Some("/home/alice")),
        "~/projetos/vokia"
    );
    let list = label_for_command_with_home(
        "ls -la /home/alice/projetos/vokia/src",
        Some("/home/alice"),
    );
    assert_eq!(list.as_deref(), Some("Listando ~/projetos/vokia/src"));
}

#[test]
fn curl_com_bearer_e_credenciais_na_url_nao_vaza_segredos() {
    let label = label_for_command(
        r#"curl -H "Authorization: Bearer sk-secret-123" https://api.github.com/repos/foo/bar"#,
    );
    assert_eq!(label.as_deref(), Some("Acessando api.github.com"));

    let with_creds = label_for_command(
        "curl https://alice:super_secret_pw@api.example.com:8443/v1/items?api_key=sk-live-99999999",
    );
    assert_eq!(with_creds.as_deref(), Some("Acessando api.example.com"));
    assert!(!with_creds.as_deref().unwrap().contains("super_secret_pw"));
    assert!(!with_creds.as_deref().unwrap().contains("sk-live"));
}

#[test]
fn redacao_mascara_tokens_env_flags_e_url_antes_do_rotulo() {
    let redacted = redact_secrets(
        r#"GITHUB_TOKEN=ghp_1234567890abcdef curl --token my-secret -H "Authorization: Bearer sk-secret-123" https://user:pass@api.github.com/x?token=abc"#,
    );
    assert!(!redacted.contains("ghp_1234567890abcdef"), "{redacted}");
    assert!(!redacted.contains("my-secret"), "{redacted}");
    assert!(!redacted.contains("sk-secret-123"), "{redacted}");
    assert!(!redacted.contains("user:pass"), "{redacted}");
    assert!(!redacted.contains("token=abc"), "{redacted}");
    assert!(redacted.contains("api.github.com"), "{redacted}");

    let search = label_for_tool("Grep", &json!({ "pattern": "Bearer sk-ant-secret123456" }));
    assert_eq!(search.as_deref(), Some("Buscando 'Bearer [oculto]'"));
}

#[test]
fn git_leitura_vs_git_escrita() {
    for sub in ["status", "diff", "log", "show", "branch", "blame"] {
        assert_eq!(
            label_for_command(&format!("git -C desktop {sub}")).as_deref(),
            Some("Verificando git"),
            "subcomando git {sub}"
        );
    }
    assert_eq!(
        label_for_command(r#"git commit -m "feat: add step labels""#).as_deref(),
        Some("Rodando git")
    );
    assert_eq!(
        label_for_command("git push origin main").as_deref(),
        Some("Rodando git")
    );
}

#[test]
fn sudo_env_e_variaveis_sao_ignorados_antes_do_programa() {
    let label = label_for_command(
        "sudo -E env RUST_LOG=debug API_KEY=sk-1234567890abcdef cargo test --quiet",
    );
    assert_eq!(label.as_deref(), Some("Rodando testes (cargo)"));

    let build = label_for_command("CI=true npm run typecheck");
    assert_eq!(build.as_deref(), Some("Compilando (npm)"));

    let vitest = label_for_command("npx vitest run");
    assert_eq!(vitest.as_deref(), Some("Rodando testes (vitest)"));

    let pytest = label_for_command("python3 -m pytest tests/");
    assert_eq!(pytest.as_deref(), Some("Rodando testes (pytest)"));

    let pw = label_for_command("playwright test");
    assert_eq!(pw.as_deref(), Some("Rodando testes (playwright)"));
}

#[test]
fn utilitarios_posix_de_leitura_e_listagem() {
    assert_eq!(
        label_for_command("cat src/main.rs | head -n 20").as_deref(),
        Some("Lendo main.rs")
    );
    assert_eq!(
        label_for_command("sed -n '1,20p' desktop/src/App.vue").as_deref(),
        Some("Lendo App.vue")
    );
    assert_eq!(
        label_for_command("jq -r '.version' desktop/package.json").as_deref(),
        Some("Lendo package.json")
    );
    assert_eq!(
        label_for_command("awk '{print $1}' Cargo.toml").as_deref(),
        Some("Lendo Cargo.toml")
    );
    assert_eq!(
        label_for_command("find src/features -name '*.vue'").as_deref(),
        Some("Listando src/features")
    );
    assert_eq!(
        label_for_command("docker ps").as_deref(),
        Some("Rodando docker")
    );
}

#[test]
fn acoes_estruturadas_do_claude_codex_opencode_e_antigravity() {
    assert_eq!(
        label_for_tool("Edit", &json!({ "file_path": "desktop/src/App.vue" })).as_deref(),
        Some("Editando App.vue")
    );
    assert_eq!(
        label_for_tool("Write", &json!({ "file_path": "src/step_labels.rs" })).as_deref(),
        Some("Editando step_labels.rs")
    );
    assert_eq!(
        label_for_tool("Glob", &json!({ "path": "src/orchestrator", "pattern": "*.rs" })).as_deref(),
        Some("Listando src/orchestrator")
    );
    assert_eq!(
        label_for_tool("Grep", &json!({ "pattern": "rate_limit" })).as_deref(),
        Some("Buscando 'rate_limit'")
    );
    assert_eq!(
        label_for_tool("WebSearch", &json!({ "query": "rust tokio process" })).as_deref(),
        Some("Pesquisando na web: 'rust tokio process'")
    );
    assert_eq!(
        label_for_tool("WebFetch", &json!({ "url": "https://docs.rs/serde/latest" })).as_deref(),
        Some("Acessando docs.rs")
    );

    let codex_read = json!({
        "type": "command_execution",
        "command": "cat src/providers.rs",
        "commandActions": [{ "type": "read", "path": "desktop/src-tauri/src/providers.rs" }]
    });
    assert_eq!(label_for_codex_item(&codex_read).as_deref(), Some("Lendo providers.rs"));

    let codex_list = json!({
        "type": "command_execution",
        "commandActions": [{ "type": "listFiles", "path": "src/features" }]
    });
    assert_eq!(label_for_codex_item(&codex_list).as_deref(), Some("Listando src/features"));

    let codex_search = json!({
        "type": "command_execution",
        "commandActions": [{ "type": "search", "query": "TurnActivity" }]
    });
    assert_eq!(label_for_codex_item(&codex_search).as_deref(), Some("Buscando 'TurnActivity'"));

    let codex_fn = json!({
        "type": "function_call",
        "name": "web_search",
        "arguments": "{\"query\":\"codex app server\"}"
    });
    assert_eq!(
        label_for_codex_item(&codex_fn).as_deref(),
        Some("Pesquisando na web: 'codex app server'")
    );

    let opencode_ev = json!({
        "type": "tool_use",
        "part": {
            "type": "tool_use",
            "tool": "read_file",
            "state": { "input": { "path": "src/events.rs" } }
        }
    });
    assert_eq!(label_for_opencode_event(&opencode_ev).as_deref(), Some("Lendo events.rs"));

    let agy_step = json!({
        "step_type": "tool_use",
        "tool_name": "run_command",
        "tool_input": { "command": "cargo check --bins" }
    });
    assert_eq!(
        label_for_antigravity_step(&agy_step).as_deref(),
        Some("Compilando (cargo)")
    );
}

#[test]
fn truncamento_de_48_caracteres_com_reticencias() {
    let long_term = "a".repeat(70);
    let label = label_for_tool("Grep", &json!({ "pattern": long_term })).unwrap();
    let expected_arg = format!("{}{ELLIPSIS}", "a".repeat(MAX_ARG_CHARS - 1));
    assert_eq!(expected_arg.chars().count(), MAX_ARG_CHARS);
    assert_eq!(label, format!("Buscando '{expected_arg}'"));

    let exact = "b".repeat(MAX_ARG_CHARS);
    assert_eq!(truncate_arg(&exact), exact);
}

#[test]
fn entrada_vazia_ou_ferramenta_desconhecida_retorna_none() {
    assert_eq!(label_for_command("   "), None);
    assert_eq!(label_for_command("cd desktop && export FOO=1"), None);
    assert_eq!(label_for_tool("mcp__vokia__list_backlog", &json!({})), None);
}
