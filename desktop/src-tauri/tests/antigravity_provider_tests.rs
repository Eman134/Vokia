use std::collections::HashSet;
use std::fs;
use url::Url;
use super::ANTIGRAVITY_PTY_DRIVER;
use std::time::{SystemTime, UNIX_EPOCH};
use crate::pty::session_resume::{
    discover_session_id, extract_resume_session_id_from_output, new_uuid_v4,
    session_exists_on_disk, snapshot_existing_session_ids,
};

#[test]
fn extracts_antigravity_resume_and_discovers_metadata_candidate() {
    assert_eq!(
        extract_resume_session_id_from_output(
            &ANTIGRAVITY_PTY_DRIVER,
            "agy --conversation 4a936d60-d264-4909-b412-3132c33a5917\n"
        )
        .as_deref(),
        Some("4a936d60-d264-4909-b412-3132c33a5917")
    );

    let root = crate::test_dirs::temp_dir().join(format!("vokia-agy-drv-{}", new_uuid_v4().unwrap()));
    let cwd = root.join("Vokia");
    fs::create_dir_all(&cwd).unwrap();
    let cwd_str = cwd.to_string_lossy().to_string();
    let agy_dir = root.join("agy");
    fs::create_dir_all(agy_dir.join("conversations")).unwrap();
    fs::create_dir_all(agy_dir.join("cache")).unwrap();

    let old_id = "cccccccc-cccc-4ccc-8ccc-cccccccccccc";
    fs::write(agy_dir.join("conversations").join(format!("{old_id}.db")), b"x").unwrap();

    let roots = vec![agy_dir.clone()];
    assert!(session_exists_on_disk(&ANTIGRAVITY_PTY_DRIVER, &roots, old_id, &cwd_str));
    let pre = snapshot_existing_session_ids(&ANTIGRAVITY_PTY_DRIVER, &roots, &cwd_str);
    assert!(pre.contains(old_id));

    let now_ms = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as u64;
    let new_id = "dddddddd-dddd-4ddd-8ddd-dddddddddddd";
    fs::write(agy_dir.join("conversations").join(format!("{new_id}.db")), b"x").unwrap();
    let uri = Url::from_file_path(&cwd).unwrap().to_string();
    fs::write(
        agy_dir.join("cache").join("conversation_metadata.json"),
        serde_json::json!({
            "conversations": {
                new_id: {
                    "summary": {
                        "ID": new_id,
                        "WorkspaceURIs": [uri],
                        "UpdatedAt": chrono::Utc::now().to_rfc3339()
                    }
                }
            }
        })
        .to_string(),
    )
    .unwrap();

    assert_eq!(
        discover_session_id(&ANTIGRAVITY_PTY_DRIVER, &roots, &cwd_str, now_ms, &pre, &HashSet::new())
            .as_deref(),
        Some(new_id)
    );
    let _ = fs::remove_dir_all(&root);
}

// O Antigravity também oferece modelos Claude; quem escolhe Gemini não pode cair neles sem pedir.
#[test]
fn gemini_fills_empty_tiers_with_its_own_models() {
    let registry = crate::providers::ProviderRegistry::seeded();
    let discovered = [
        "claude-opus-5-5-low",
        "claude-sonnet-5-5-medium",
        "gemini-4-neon-high",
        "gemini-4-neon-medium",
        "gemini-4-neon-low",
        "gemini-pro-orchestrator",
    ];
    registry
        .update_cached_models("antigravity", discovered.map(String::from).to_vec())
        .unwrap();

    let provider = registry.get("antigravity").unwrap();
    assert_eq!(provider.default_model, "gemini-4-neon-high");
    assert_eq!(provider.tiers.basic, "gemini-4-neon-low");
    assert_eq!(provider.tiers.intermediate, "gemini-4-neon-medium");
    assert_eq!(provider.tiers.advanced, "gemini-4-neon-high");
    assert_eq!(provider.models.len(), discovered.len());
}

#[test]
fn provider_with_only_foreign_models_still_fills_its_tiers() {
    let registry = crate::providers::ProviderRegistry::seeded();
    registry
        .update_cached_models("antigravity", vec!["claude-sonnet-5-5-medium".to_string()])
        .unwrap();

    let provider = registry.get("antigravity").unwrap();
    assert_eq!(provider.default_model, "claude-sonnet-5-5-medium");
    assert_eq!(provider.tiers.intermediate, "claude-sonnet-5-5-medium");
}
