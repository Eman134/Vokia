use super::*;

fn auto() -> AdvisorSettings {
    AdvisorSettings { mode: AdvisorMode::Auto, ..AdvisorSettings::default() }
}

#[test]
fn default_is_off_and_cheap() {
    let settings = AdvisorSettings::default();
    assert_eq!(settings.mode, AdvisorMode::Off);
    assert_eq!(settings.light_tier, ModelTier::Basic);
}

#[test]
fn project_without_override_inherits_the_app_default() {
    let config = AdvisorConfig::default().with_settings(None, Some(auto())).unwrap();
    assert_eq!(config.settings_for(7).mode, AdvisorMode::Auto);
}

#[test]
fn project_override_wins_and_can_be_cleared() {
    let config = AdvisorConfig::default()
        .with_settings(Some(7), Some(auto()))
        .unwrap();
    assert_eq!(config.settings_for(7).mode, AdvisorMode::Auto);
    assert_eq!(config.settings_for(8).mode, AdvisorMode::Off);
    let cleared = config.with_settings(Some(7), None).unwrap();
    assert_eq!(cleared.settings_for(7).mode, AdvisorMode::Off);
}

#[test]
fn consult_limit_outside_range_is_rejected() {
    for bad in [0, MAX_CONSULTS_PER_STEP_LIMIT + 1] {
        let settings = AdvisorSettings { max_consults_per_step: bad, ..AdvisorSettings::default() };
        assert!(AdvisorConfig::default().with_settings(None, Some(settings)).is_err(), "{bad}");
    }
}

#[test]
fn clearing_the_app_default_without_settings_is_an_error() {
    assert!(AdvisorConfig::default().with_settings(None, None).is_err());
}

#[test]
fn partial_json_fills_missing_fields_with_defaults() {
    let config: AdvisorConfig = serde_json::from_str(r#"{"defaults":{"mode":"ask"}}"#).unwrap();
    assert_eq!(config.defaults.mode, AdvisorMode::Ask);
    assert!(config.defaults.review);
    assert!(config.defaults.delegation_review);
    assert_eq!(config.defaults.max_review_rounds, DEFAULT_MAX_REVIEW_ROUNDS);
}

#[test]
fn review_rounds_outside_range_is_rejected() {
    for bad in [0, MAX_REVIEW_ROUNDS_LIMIT + 1] {
        let settings = AdvisorSettings { max_review_rounds: bad, ..AdvisorSettings::default() };
        assert!(AdvisorConfig::default().with_settings(None, Some(settings)).is_err(), "{bad}");
    }
}
