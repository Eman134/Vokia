use super::{build_roster_summary, pick_initial_member};
use crate::agents::{AgentRegistry, Team};
use crate::db::{Db, EphemeralMember, EphemeralRoom, NewProject};

fn sample_room(members: Vec<EphemeralMember>) -> EphemeralRoom {
    EphemeralRoom {
        id: "r1".into(),
        kind: "channel".into(),
        title: "Test".into(),
        project_id: None,
        members,
        instructions: String::new(),
        auto_cleanup_hours: None,
        created_at: 0,
        last_activity_at: 0,
        is_temporary: false,
        provider_id: Some("claude".into()),
        model: None,
        reasoning_effort: None,
        is_concluded: false,
    }
}

fn default_team() -> Team {
    let dir = crate::test_dirs::temp_dir().join("vokia-ephemeral-routing-test");
    AgentRegistry::load(&dir).team().expect("team")
}

#[test]
fn routes_to_explicit_mention_before_coordinator() {
    let team = default_team();
    let room = sample_room(vec![
        EphemeralMember {
            project_id: None,
            agent_id: "ember".into(),
            agent_name: Some("Ember".into()),
            avatar: None,
        },
        EphemeralMember {
            project_id: None,
            agent_id: "argo".into(),
            agent_name: Some("Argo".into()),
            avatar: None,
        },
    ]);
    let chosen = pick_initial_member(&room, "@Argo revisa esse módulo", Some(&team), None);
    assert_eq!(chosen.agent_id, "argo");
}

#[test]
fn picks_coordinator_when_no_mention_and_builds_roster() {
    let team = default_team();
    let room = sample_room(vec![
        EphemeralMember {
            project_id: None,
            agent_id: "argo".into(),
            agent_name: Some("Argo".into()),
            avatar: None,
        },
        EphemeralMember {
            project_id: None,
            agent_id: "ember".into(),
            agent_name: Some("Ember".into()),
            avatar: None,
        },
    ]);
    let chosen = pick_initial_member(&room, "planeja a refatoração", Some(&team), None);
    assert_eq!(chosen.agent_id, "ember");

    let roster = build_roster_summary(&room, Some(&team), "ember").expect("roster");
    assert!(roster.contains("Argo"));
    assert!(!roster.contains("id: ember"));
}

#[test]
fn extracts_text_delegation_and_strips_line() {
    let team = default_team();
    let reply = "Vou pedir ao @Scout para levantar tudo.\n\n@Scout: Liste todos os comandos da CLI do Vokia.";
    let (visible, delegation) = super::extract_text_delegation(reply, "ember", Some(&team));
    let (target, req) = delegation.expect("should detect @Scout delegation");
    assert_eq!(target.as_str(), "scout");
    assert_eq!(req, "Liste todos os comandos da CLI do Vokia.");
    assert_eq!(visible.trim(), "Vou pedir ao @Scout para levantar tudo.");
}

#[test]
fn recovers_prose_delegation_for_single_unambiguous_colleague() {
    let team = default_team();
    let post_reply = "Vou delegar ao Scout a extração do post e do vídeo de `https://fxtwitter.com/joshiscoding/status/2135791210740817988` e a análise completa do conteúdo.";
    let (visible, delegation) = super::extract_text_delegation(post_reply, "ember", Some(&team));
    let (target, req) = delegation.expect("should recover prose delegation to Scout");
    assert_eq!(target.as_str(), "scout");
    assert_eq!(req, post_reply);
    assert_eq!(visible, post_reply);

    let ui_reply = "Vou delegar ao Lumen a remoção do indicador de \"ritmo alto\" no modal de uso dos planos e o ajuste de posicionamento para abrir um pouco mais para a direita, junto com a imagem anexada.";
    let (_, delegation) = super::extract_text_delegation(ui_reply, "ember", Some(&team));
    let (target, _) = delegation.expect("should recover prose delegation to Lumen");
    assert_eq!(target.as_str(), "lumen");

    let en_reply = "I'll delegate to Scout the extraction and analysis of this post.";
    let (_, delegation) = super::extract_text_delegation(en_reply, "ember", Some(&team));
    let (target, _) = delegation.expect("should recover English prose delegation to Scout");
    assert_eq!(target.as_str(), "scout");
}

#[test]
fn ignores_negated_question_or_ambiguous_prose_delegation() {
    let team = default_team();
    for reply in [
        "Não vou delegar ao Scout porque já sei a resposta.",
        "Quer que eu delegue ao Scout a análise deste post?",
        "Vou delegar ao Lumen e ao Flint as alterações do modal.",
        "O Scout é o pesquisador do time.",
        "Vou delegar ao Ember a coordenação disso.",
    ] {
        let (_, delegation) = super::extract_text_delegation(reply, "ember", Some(&team));
        assert!(delegation.is_none(), "must not delegate for: {reply}");
    }
}

#[test]
fn never_pairs_the_room_default_provider_with_the_agent_model() {
    let team = default_team();
    let mut ember = team.named("ember").and_then(|a| team.profile(&a)).expect("ember").clone();
    ember.cli = "antigravity".into();
    ember.model = "gemini-project".into();
    let dir = crate::test_dirs::temp_dir().join(format!("vokia-ephemeral-routing-db-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    let db = Db::open(&dir).expect("db");
    let project = db
        .insert_project(&NewProject {
            name: "Vokia",
            symbol: "V",
            description: "",
            path: dir.to_str().expect("utf-8"),
            origin_kind: "local",
            origin_repo: None,
        })
        .expect("project");
    let mut scribe = ember.clone();
    scribe.id = crate::agents::Agent::from_stored("scribe").expect("id");
    scribe.name = "Scribe".into();
    db.seed_project_agents_if_empty(project.id, &[scribe]).expect("agent");
    let mut room = sample_room(vec![EphemeralMember {
        project_id: None,
        agent_id: "scribe".into(),
        agent_name: None,
        avatar: None,
    }]);
    room.project_id = Some(project.id);

    let resolved = pick_initial_member(&room, "oi", Some(&team), Some(&db));

    assert_eq!(resolved.profile.cli, "antigravity");
    assert_eq!(resolved.profile.model, "gemini-project");
    drop(db);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn keeps_the_model_pinned_in_the_room() {
    let team = default_team();
    let mut room = sample_room(vec![EphemeralMember {
        project_id: None,
        agent_id: "ember".into(),
        agent_name: None,
        avatar: None,
    }]);
    room.provider_id = Some("antigravity".into());
    room.model = Some("gemini-pinned".into());

    let resolved = pick_initial_member(&room, "oi", Some(&team), None);

    assert_eq!(resolved.profile.cli, "antigravity");
    assert_eq!(resolved.profile.model, "gemini-pinned");
}

#[test]
fn direct_provider_room_ignores_agent_mentions_and_preserves_model_and_effort() {
    let team = default_team();
    let mut room = sample_room(Vec::new());
    room.provider_id = Some("claude".into());
    room.model = Some("opus".into());
    room.reasoning_effort = Some("medium".into());

    let resolved = pick_initial_member(&room, "@Argo revisa esse arquivo", Some(&team), None);

    assert_eq!(resolved.agent_id, "claude");
    assert_eq!(resolved.profile.cli, "claude");
    assert_eq!(resolved.profile.model, "opus");
    assert_eq!(resolved.profile.reasoning_effort.as_deref(), Some("medium"));
    assert!(!resolved.profile.follow_default_llm);
}
