use std::collections::HashSet;
use std::path::PathBuf;
use std::time::UNIX_EPOCH;
use super::{
    discover_session_id, extract_flag_value, extract_resume_session_id_from_output, is_uuid_like,
    new_uuid_v4, resolve_driver, session_exists_on_disk, PtySessionDriver,
};
use crate::providers::ProviderProtocol;
use std::time::SystemTime;

struct FakeDriver {
    candidates: Vec<(String, u64)>,
    exists: bool,
}

impl PtySessionDriver for FakeDriver {
    fn id(&self) -> &'static str {
        "fake"
    }

    fn matches_program(&self, stem: &str) -> bool {
        stem == "fakecli"
    }

    fn matches_provider(&self, provider_id: &str, _protocol: ProviderProtocol) -> bool {
        provider_id == "fake"
    }

    fn extract_resume_id_from_tokens(&self, tokens: &[&str]) -> Option<String> {
        extract_flag_value(tokens, &["--fake-resume"]).map(ToString::to_string)
    }

    fn session_exists(&self, _roots: &[PathBuf], _session_id: &str, _cwd: &str) -> bool {
        self.exists
    }

    fn list_session_candidates(
        &self,
        _roots: &[PathBuf],
        _cwd_key: &str,
        _min_time_ms: Option<u64>,
    ) -> Vec<(String, u64)> {
        self.candidates.clone()
    }
}

struct FallbackDriver;

impl PtySessionDriver for FallbackDriver {
    fn id(&self) -> &'static str {
        "fallback"
    }

    fn matches_program(&self, _stem: &str) -> bool {
        false
    }

    fn matches_provider(&self, _provider_id: &str, _protocol: ProviderProtocol) -> bool {
        false
    }

    fn supports_session_resume(&self) -> bool {
        false
    }
}

#[test]
fn generates_valid_uuid_v4() {
    let a = new_uuid_v4().unwrap();
    let b = new_uuid_v4().unwrap();
    assert_ne!(a, b);
    assert!(is_uuid_like(&a));
    assert!(is_uuid_like(&b));
    assert_eq!(&a[14..15], "4");
}

#[test]
fn resolves_driver_polymorphically_and_guards_shell_wrappers() {
    let fake = FakeDriver {
        candidates: Vec::new(),
        exists: false,
    };
    let fallback = FallbackDriver;
    let drivers: [&dyn PtySessionDriver; 1] = [&fake];

    assert_eq!(
        resolve_driver(&drivers, &fallback, "custom", ProviderProtocol::GenericCli, "fakecli").id(),
        "fake"
    );
    assert_eq!(
        resolve_driver(&drivers, &fallback, "fake", ProviderProtocol::GenericCli, "other").id(),
        "fake"
    );
    assert_eq!(
        resolve_driver(&drivers, &fallback, "fake", ProviderProtocol::GenericCli, "pwsh").id(),
        "fallback"
    );
}

#[test]
fn global_functions_dispatch_to_driver_and_filter_claimed_or_stale_candidates() {
    let now_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as u64;
    let fake = FakeDriver {
        candidates: vec![
            ("old-id".to_string(), now_ms - 60_000),
            ("pre-id".to_string(), now_ms + 100),
            ("claimed-id".to_string(), now_ms + 200),
            ("winner-id".to_string(), now_ms + 300),
        ],
        exists: true,
    };

    let out = "\x1b[32mResume:\x1b[0m\r\nfakecli --fake-resume \"abc-123\"\r\n";
    assert_eq!(
        extract_resume_session_id_from_output(&fake, out).as_deref(),
        Some("abc-123")
    );
    assert!(session_exists_on_disk(&fake, &[], "abc-123", "C:/Vokia"));

    let pre = HashSet::from(["pre-id".to_string()]);
    let claimed = HashSet::from(["claimed-id".to_string()]);
    assert_eq!(
        discover_session_id(&fake, &[], "C:/Vokia", now_ms, &pre, &claimed).as_deref(),
        Some("winner-id")
    );
}
