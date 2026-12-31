use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::json;
use tauri::Manager;

use super::run;
use crate::agents::{
    BuiltinLlmChoice,
    should_notify_agent, Agent, AgentDraft, AgentError, AgentProfile, AgentRegistry,
    NotificationKind,
};
use crate::claude::{agent_command, Access, ProjectAccess};
use crate::mcp::support::build_app;
use crate::orchestrator::adapters::{antigravity, codex};
use crate::permissions::ExecutionMode;
use crate::providers::{ModelTier, ProviderRegistry};

static NEXT_DIR: AtomicU32 = AtomicU32::new(0);

fn temp_dir(prefix: &str) -> PathBuf {
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-{prefix}-{}-{}",
        std::process::id(),
        NEXT_DIR.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn agent_settings_persist_new_fields_and_load_legacy_json() {
    let dir = temp_dir("agent-settings-persist");
    let providers = ProviderRegistry::seeded();

    // 1. Criar agente com todos os novos campos
    let registry = AgentRegistry::load(&dir);
    let draft = AgentDraft {
        name: "Lyra".to_string(),
        role: "Tech Lead".to_string(),
        role_id: None,
        avatar: "onix".to_string(),
        cli: "claude".to_string(),
        model: "sonnet".to_string(),
        command: "claude".to_string(),
        title: Some("  Arquiteta de APIs  ".to_string()),
        description: Some("Responsável por contratos HTTP e revisão técnica.".to_string()),
        chat_color: Some("project-teal".to_string()),
        extra_dirs: vec![
            " C:/repos/shared ".to_string(),
            "C:/repos/shared".to_string(),
            "".to_string(),
            "D:/docs".to_string(),
        ],
        notification_mode: Some("needs_me".to_string()),
        backup_mode: Some("auto".to_string()),
        ..Default::default()
    };
    let created = registry.create(&draft, &providers).expect("create lyra");
    assert_eq!(created.title.as_deref(), Some("Arquiteta de APIs"));
    assert_eq!(
        created.description.as_deref(),
        Some("Responsável por contratos HTTP e revisão técnica.")
    );
    assert_eq!(created.chat_color.as_deref(), Some("project-teal"));
    assert_eq!(created.extra_dirs, vec!["C:/repos/shared", "D:/docs"]);
    assert_eq!(created.notification_mode.as_deref(), Some("needs_me"));
    assert_eq!(created.backup_mode.as_deref(), Some("auto"));

    // 2. Recarregar do disco e conferir persistência
    let reloaded = AgentRegistry::load(&dir);
    let team = reloaded.team().unwrap();
    let stored = team.profile(&created.id).expect("lyra reloaded");
    assert_eq!(stored, &created);

    // 3. Validar rejeição de valores inválidos
    let bad_notif = AgentDraft {
        name: "BadNotif".to_string(),
        avatar: "ambar".to_string(),
        notification_mode: Some("invalid".to_string()),
        ..draft.clone()
    };
    assert!(matches!(
        reloaded.create(&bad_notif, &providers),
        Err(AgentError::InvalidNotificationMode(_))
    ));

    let bad_backup = AgentDraft {
        name: "BadBackup".to_string(),
        avatar: "ambar".to_string(),
        backup_mode: Some("nope".to_string()),
        ..draft
    };
    assert!(matches!(
        reloaded.create(&bad_backup, &providers),
        Err(AgentError::InvalidBackupMode(_))
    ));

    // 4. Retrocompatibilidade: JSON legado sem os novos campos carrega normalmente
    let legacy_dir = temp_dir("agent-settings-legacy");
    fs::write(
        legacy_dir.join("agents.json"),
        serde_json::to_string_pretty(&json!({
            "version": 1,
            "rosterMigrated": true,
            "agents": [{
                "id": "argo",
                "name": "Argo",
                "role": "Tech Lead",
                "avatar": "quarzo",
                "cli": "claude",
                "model": "haiku",
                "command": "claude",
                "followDefaultLlm": true,
                "fallback": []
            }]
        }))
        .unwrap(),
    )
    .unwrap();
    let legacy_registry = AgentRegistry::load(&legacy_dir);
    let legacy_team = legacy_registry.team().unwrap();
    let argo = legacy_team.profile(&Agent::argo()).expect("argo");
    assert_eq!(argo.title, None);
    assert_eq!(argo.description, None);
    assert_eq!(argo.chat_color, None);
    assert!(argo.extra_dirs.is_empty());
    assert_eq!(argo.notification_mode, None);
    assert_eq!(argo.backup_mode, None);

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&legacy_dir);
}

#[test]
fn dispatcher_update_agent_persists_new_fields_and_returns_in_list_agents() {
    let dir = temp_dir("dispatcher-agent-settings");
    let app = build_app(&dir);

    tauri::async_runtime::block_on(async {
        let updated = run(
            app.handle(),
            None,
            None,
            None,
            "update_agent",
            json!({
                "id": "argo",
                "draft": {
                    "name": "Argo",
                    "role": "Tech Lead",
                    "avatar": "quarzo",
                    "cli": "claude",
                    "model": "sonnet",
                    "command": "claude",
                    "followDefaultLlm": false,
                    "fallback": [],
                    "title": "Líder técnico",
                    "description": "Coordena revisões e decisões de arquitetura",
                    "chatColor": "accent",
                    "extraDirs": ["C:/extra/one", "C:/extra/two"],
                    "notificationMode": "mute",
                    "backupMode": "ask"
                }
            }),
        )
        .await
        .expect("update_agent via dispatcher");

        assert_eq!(updated["title"], "Líder técnico");
        assert_eq!(
            updated["description"],
            "Coordena revisões e decisões de arquitetura"
        );
        assert_eq!(updated["chatColor"], "accent");
        assert_eq!(
            updated["extraDirs"],
            json!(["C:/extra/one", "C:/extra/two"])
        );
        assert_eq!(updated["notificationMode"], "mute");
        assert_eq!(updated["backupMode"], "ask");

        let listed = run(app.handle(), None, None, None, "list_agents", json!({}))
            .await
            .expect("list_agents via dispatcher");
        let agents = listed["agents"].as_array().expect("agents array");
        let argo = agents
            .iter()
            .find(|a| a["id"] == "argo")
            .expect("argo in list_agents");
        assert_eq!(argo["title"], "Líder técnico");
        assert_eq!(
            argo["extraDirs"],
            json!(["C:/extra/one", "C:/extra/two"])
        );
        assert_eq!(argo["notificationMode"], "mute");
        assert_eq!(argo["backupMode"], "ask");
    });

    // Também verifica no AgentRegistry diretamente
    let registry = app.state::<AgentRegistry>();
    let team = registry.team().unwrap();
    let profile = team.profile(&Agent::argo()).unwrap();
    assert_eq!(profile.notification_mode.as_deref(), Some("mute"));
    assert_eq!(profile.extra_dirs, vec!["C:/extra/one", "C:/extra/two"]);

    drop(app);
    let _ = fs::remove_dir_all(&dir);
}

// Falhas cobertas: perfil gravado só com o nome do papel (o nome não existia no cadastro e a edição era recusada),
// renomear o papel quebrando os agentes que o usam, e um nome desatualizado vencendo o id.
#[test]
fn agente_segue_o_papel_pelo_id_mesmo_depois_de_renomeado() {
    let dir = temp_dir("agent-role-id");
    let app = build_app(&dir);
    let draft = |role: &str, role_id: serde_json::Value| {
        json!({
            "id": "argo",
            "draft": {
                "name": "Argo", "role": role, "roleId": role_id, "avatar": "quarzo", "cli": "claude",
                "model": "sonnet", "command": "claude", "followDefaultLlm": false, "fallback": []
            }
        })
    };

    tauri::async_runtime::block_on(async {
        let created = run(app.handle(), None, None, None, "role_create", json!({ "draft": { "name": "Arquiteta", "description": "", "instructions": "" } }))
            .await
            .expect("role_create");
        let role_id = created["id"].as_str().expect("id do papel").to_string();

        let by_name = run(app.handle(), None, None, None, "update_agent", draft("arquiteta", json!(null))).await.expect("papel legado por nome");
        assert_eq!(by_name["roleId"], json!(role_id));
        assert_eq!(by_name["role"], "Arquiteta", "o nome gravado é o do cadastro");

        run(
            app.handle(),
            None,
            None,
            None,
            "role_update",
            json!({ "id": role_id, "edit": { "name": "Arquitetura", "description": "", "instructions": "" } }),
        )
        .await
        .expect("renomear o papel");
        let listed = run(app.handle(), None, None, None, "list_agents", json!({})).await.expect("list_agents");
        let argo = listed["agents"].as_array().and_then(|agents| agents.iter().find(|a| a["id"] == "argo")).expect("argo");
        assert_eq!(argo["role"], "Arquitetura", "o agente acompanha o novo nome do papel");
        assert_eq!(argo["roleId"], json!(role_id));

        let stale = run(app.handle(), None, None, None, "update_agent", draft("Arquiteta", json!(role_id))).await.expect("id vale sobre nome velho");
        assert_eq!(stale["role"], "Arquitetura");

        let missing = run(app.handle(), None, None, None, "update_agent", draft("Papel inexistente", json!(null))).await;
        assert!(missing.is_err(), "papel desconhecido continua sendo recusado");
    });

    drop(app);
    let _ = fs::remove_dir_all(&dir);
}

// Falha coberta: agents.json com o nome de um papel que o roles.json não tem (cadastros semeados em idiomas diferentes).
#[test]
fn papel_gravado_so_pelo_nome_e_cadastrado_e_ligado_ao_agente_na_carga() {
    let dir = temp_dir("agent-role-legacy");
    fs::write(
        dir.join("roles.json"),
        r#"{"version":1,"roles":[{"id":"frontend-developer","name":"Frontend Developer","description":"","instructions":""}]}"#,
    )
    .unwrap();
    let agents = AgentRegistry::load(&dir);
    let roles = crate::roles::RoleRegistry::load(&dir, &agents);
    let team = agents.team().unwrap();
    let lumen = team.profiles().iter().find(|p| p.role_id.is_none() && !p.builtin).expect("agente sem role_id").clone();
    assert!(roles.resolve(None, &lumen.role).is_err(), "o papel {} ainda não está no cadastro", lumen.role);

    roles.adopt_missing(team.profiles()).unwrap();
    agents.backfill_role_ids(|name| roles.resolve(None, name).ok().map(|role| role.id)).unwrap();

    let linked = agents.team().unwrap();
    let after = linked.profile(&lumen.id).unwrap();
    let role = roles.resolve(after.role_id.as_deref(), &after.role).expect("papel cadastrado");
    assert_eq!(after.role_id.as_deref(), Some(role.id.as_str()));
    assert!(roles.list().unwrap().iter().any(|known| known.id == "frontend-developer"), "papéis existentes ficam");

    let reloaded = AgentRegistry::load(&dir);
    assert_eq!(reloaded.team().unwrap().profile(&lumen.id).unwrap().role_id, after.role_id, "o id fica gravado");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn extra_dirs_are_passed_as_add_dir_to_adapters() {
    let extra = vec![
        "C:/shared/lib".to_string(),
        "D:/reference/specs".to_string(),
    ];
    let access = Access::Project(ProjectAccess {
        dir: Path::new("C:/project"),
        attachments: Path::new("C:/attachments"),
        extra_dirs: &extra,
        mode: ExecutionMode::Auto,
        builtin_tools: true,
    });

    let assert_has_extra_dirs = |cmd: &tokio::process::Command| {
        let args: Vec<String> = cmd
            .as_std()
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        for expected in &extra {
            let found = args
                .windows(2)
                .any(|pair| pair[0] == "--add-dir" && &pair[1] == expected);
            assert!(
                found,
                "esperava --add-dir {expected} nos argumentos: {args:?}"
            );
        }
    };

    let claude_cmd = agent_command(
        Path::new("claude"),
        &[],
        &[],
        "role",
        "sonnet",
        access,
        None,
    );
    assert_has_extra_dirs(&claude_cmd);

    let codex_cmd = codex::build_command(Path::new("codex"), &[], "gpt-6-luna", access, None);
    assert_has_extra_dirs(&codex_cmd);

    let agy_cmd = antigravity::build_command_with_resume(
        Path::new("agy"),
        &[],
        "role",
        "gemini-4-hydrogen-medium",
        access,
        "msg",
        None,
    );
    assert_has_extra_dirs(&agy_cmd);
}

#[test]
fn notification_mode_controls_native_notification_eligibility() {
    let make_profile = |mode: Option<&str>| -> AgentProfile {
        AgentProfile {
            id: Agent::argo(),
            name: "Argo".to_string(),
            role: "Tech Lead".to_string(),
            role_id: None,
            avatar: "quarzo".to_string(),
            cli: "claude".to_string(),
            model: "sonnet".to_string(),
            model_tier: None,
            reasoning_effort: None,
            follow_default_llm: false,
            economy_model: None,
            fallback: Vec::new(),
            command: "claude".to_string(),
            builtin: false,
            extra_instructions: String::new(),
            title: None,
            description: None,
            chat_color: None,
            extra_dirs: Vec::new(),
            notification_mode: mode.map(str::to_string),
            backup_mode: None,
        }
    };

    let default_profile = make_profile(Some("default"));
    assert!(should_notify_agent(
        Some(&default_profile),
        NotificationKind::TurnFinished
    ));
    assert!(should_notify_agent(
        Some(&default_profile),
        NotificationKind::NeedsUser
    ));

    let needs_me_profile = make_profile(Some("needs_me"));
    assert!(!should_notify_agent(
        Some(&needs_me_profile),
        NotificationKind::TurnFinished
    ));
    assert!(should_notify_agent(
        Some(&needs_me_profile),
        NotificationKind::NeedsUser
    ));

    let muted_profile = make_profile(Some("mute"));
    assert!(!should_notify_agent(
        Some(&muted_profile),
        NotificationKind::TurnFinished
    ));
    assert!(!should_notify_agent(
        Some(&muted_profile),
        NotificationKind::NeedsUser
    ));

    // Sem perfil ou notification_mode None segue o padrão do app
    assert!(should_notify_agent(None, NotificationKind::TurnFinished));
}

#[test]
fn sequential_unique_agent_ids_and_indicative_names() {
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-agent-seq-ids-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();

    let registry = AgentRegistry::load(&dir);
    let providers = ProviderRegistry::seeded();

    let make_draft = |name: &str, avatar: &str| AgentDraft {
        name: name.to_string(),
        role: "Researcher".to_string(),
        role_id: None,
        avatar: avatar.to_string(),
        cli: "claude".to_string(),
        model: "sonnet".to_string(),
        model_tier: None,
        reasoning_effort: None,
        follow_default_llm: false,
        economy_model: None,
        fallback: Vec::new(),
        command: "claude".to_string(),
        title: None,
        description: None,
        chat_color: None,
        extra_dirs: Vec::new(),
        notification_mode: None,
        backup_mode: None,
    };

    let first = registry.create(&make_draft("Atlas", "onix"), &providers).unwrap();
    assert_eq!(first.id.as_str(), "agent1");
    assert_eq!(first.name, "Atlas");

    let second = registry.create(&make_draft("Nova", "ambar"), &providers).unwrap();
    assert_eq!(second.id.as_str(), "agent2");
    assert_eq!(second.name, "Nova");

    // Remover agent1 não reutiliza o id sequencial
    registry.remove(&first.id).unwrap();
    let third = registry.create(&make_draft("Luna", "onix"), &providers).unwrap();
    assert_eq!(third.id.as_str(), "agent3");

    // Renomear mantém o id fixo
    let renamed = registry
        .update(&second.id, &make_draft("Marquinho", "ambar"), &providers)
        .unwrap();
    assert_eq!(renamed.id.as_str(), "agent2");
    assert_eq!(renamed.name, "Marquinho");

    // Recarregar do disco preserva ids, nomes indicativos e contador sequencial
    let reloaded = AgentRegistry::load(&dir);
    let team = reloaded.team().unwrap();
    assert_eq!(team.profile(&second.id).unwrap().name, "Marquinho");
    let fourth = reloaded.create(&make_draft("Vega", "ambar-rubi"), &providers).unwrap();
    assert_eq!(fourth.id.as_str(), "agent4");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn loads_agents_json_when_id_differs_from_name() {
    let dir = crate::test_dirs::temp_dir().join(format!(
        "vokia-agent-id-name-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&dir).unwrap();

    let json = serde_json::json!({
        "version": 1,
        "rosterMigrated": true,
        "agents": [
            {
                "id": "marco",
                "name": "Marquinho",
                "role": "Diretor de Vídeo",
                "avatar": "ambar",
                "cli": "claude",
                "model": "sonnet",
                "command": "claude",
                "followDefaultLlm": true,
                "fallback": []
            }
        ],
        "instructions": {
            "marco": "Diretor do time."
        }
    });
    fs::write(dir.join("agents.json"), serde_json::to_string_pretty(&json).unwrap()).unwrap();

    let registry = AgentRegistry::load(&dir);
    let team = registry.team().expect("deve carregar mesmo com id != slug do nome");
    let marco = team.profiles().iter().find(|p| p.id.as_str() == "marco").unwrap();
    assert_eq!(marco.name, "Marquinho");
    assert_eq!(marco.extra_instructions, "Diretor do time.");

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn o_app_nao_escolhe_provedor_pelo_usuario() {
    let dir = temp_dir("agent-no-default-provider");
    let providers = ProviderRegistry::seeded();
    let registry = AgentRegistry::load(&dir);

    let team = registry.team().expect("time inicial");
    assert!(
        team.profiles().iter().all(|profile| profile.cli.is_empty() && profile.model.is_empty()),
        "nenhum agente nasce preso a um provedor: {:?}",
        team.profiles().iter().map(|p| (&p.name, &p.cli, &p.model)).collect::<Vec<_>>()
    );

    let following = AgentDraft {
        name: "Lyra".to_string(),
        role: "Tech Lead".to_string(),
        role_id: None,
        avatar: "onix-negro".to_string(),
        follow_default_llm: true,
        model_tier: Some(ModelTier::Basic),
        ..Default::default()
    };
    let created = registry.create(&following, &providers).expect("segue o LLM padrão do usuário");
    assert_eq!(created.cli, "");
    assert_eq!(created.model, "");

    let without_choice = AgentDraft {
        name: "Orion".to_string(),
        role: "Backend".to_string(),
        role_id: None,
        avatar: "selene-ouro".to_string(),
        follow_default_llm: false,
        ..Default::default()
    };
    let refused = registry.create(&without_choice, &providers);
    assert!(matches!(refused, Err(AgentError::ProviderRequired)), "{refused:?}");

    let ember = Agent::ember();
    let kept = registry
        .update_builtin_llm(
            &ember,
            BuiltinLlmChoice {
                cli: None,
                model_tier: Some(ModelTier::Basic),
                model: None,
                reasoning_effort: None,
                economy_model: None,
                fallback: Vec::new(),
                follow_default_llm: Some(true),
            },
            &providers,
        )
        .expect("Ember segue o LLM padrão sem provedor próprio");
    assert_eq!(kept.cli, "", "o app não escolhe o primeiro provedor com ferramentas");
    assert!(matches!(
        registry.update_builtin_llm(
            &ember,
            BuiltinLlmChoice {
                cli: None,
                model_tier: None,
                model: None,
                reasoning_effort: None,
                economy_model: None,
                fallback: Vec::new(),
                follow_default_llm: Some(false),
            },
            &providers,
        ),
        Err(AgentError::ProviderRequired)
    ));

    let _ = fs::remove_dir_all(&dir);
}


#[test]
fn id_de_agente_digitado_com_maiuscula_ou_espacos_vale_pelo_id_gravado() {
    let dir = temp_dir("dispatcher-agent-id-formatado");
    let app = build_app(&dir);

    tauri::async_runtime::block_on(async {
        let updated = run(
            app.handle(),
            None,
            None,
            None,
            "update_agent",
            json!({
                "id": " ARGO ",
                "draft": {
                    "name": "Argo",
                    "role": "Tech Lead",
                    "avatar": "quarzo",
                    "cli": "claude",
                    "model": "sonnet",
                    "command": "claude",
                    "followDefaultLlm": false,
                    "fallback": [],
                    "title": "Líder técnico"
                }
            }),
        )
        .await
        .expect("id formatado resolve o agente existente");
        assert_eq!(updated["id"], "argo");
        assert_eq!(updated["title"], "Líder técnico");
    });

    assert_eq!(Agent::from_stored("Lúmen"), Some(Agent::lumen()));
    assert_eq!(Agent::from_stored("agente x"), None, "espaço interno não vira outro agente");
    assert_eq!(
        serde_json::from_value::<crate::events::Speaker>(json!("User")).unwrap(),
        crate::events::Speaker::User,
        "o usuário não vira um agente chamado user"
    );
    assert_eq!(
        serde_json::from_value::<crate::events::Speaker>(json!(" Lumen ")).unwrap(),
        crate::events::Speaker::Agent(Agent::lumen())
    );

    let _ = fs::remove_dir_all(&dir);
}

fn seeded_agents_json(dir: &Path) -> serde_json::Value {
    drop(AgentRegistry::load(dir));
    serde_json::from_str(&fs::read_to_string(dir.join("agents.json")).unwrap()).unwrap()
}

#[test]
fn legacy_id_whose_new_id_already_exists_does_not_block_loading() {
    let dir = temp_dir("agents-legacy-collision");
    let mut file = seeded_agents_json(&dir);
    let agents = file["agents"].as_array_mut().unwrap();
    let mut legacy = agents.iter().find(|agent| agent["id"] == "vigil").unwrap().clone();
    legacy["id"] = json!("sentry");
    legacy["name"] = json!("Sentry");
    legacy["avatar"] = json!("onix-negro");
    agents.insert(0, legacy);
    fs::write(dir.join("agents.json"), file.to_string()).unwrap();

    let team = AgentRegistry::load(&dir).team().expect("o time carrega apesar do id legado repetido");

    let ids: Vec<&str> = team.ids().map(|id| id.as_str()).collect();
    assert_eq!(ids.iter().filter(|id| **id == "vigil").count(), 1);
    assert!(!ids.contains(&"sentry"));
    let rewritten = fs::read_to_string(dir.join("agents.json")).unwrap();
    assert!(!rewritten.contains("\"sentry\""));
}

#[test]
fn unreadable_agents_file_is_quarantined_and_roster_restored() {
    let dir = temp_dir("agents-quarantine");
    seeded_agents_json(&dir);
    fs::write(dir.join("agents.json"), "{ nao e json").unwrap();

    let team = AgentRegistry::load(&dir).team().expect("o app abre com o elenco inicial");

    assert!(team.ids().any(|id| id.as_str() == "vigil"));
    let quarantined: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .filter_map(|entry| entry.ok())
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("agents.json.invalido-"))
        .collect();
    assert_eq!(quarantined.len(), 1);
    assert_eq!(fs::read_to_string(quarantined[0].path()).unwrap(), "{ nao e json");
}
