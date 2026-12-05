use super::*;

fn choice(tier: Option<ModelTier>, model: &str, effort: Option<&str>) -> ModelChoice {
    ModelChoice {
        tier,
        model: model.to_string(),
        effort: effort.map(str::to_string),
    }
}

fn capped(tier: ModelTier, effort: &str) -> EconomyConfig {
    EconomyConfig {
        tier_cap: Some(tier),
        effort_cap: Some(effort.to_string()),
        ..EconomyConfig::default()
    }
}

#[test]
fn higher_tier_and_effort_come_down_to_the_cap() {
    let config = capped(ModelTier::Intermediate, "medium");
    let out = config.constrain(&Agent::ember(), None, choice(Some(ModelTier::Advanced), "", Some("high")));
    assert_eq!((out.tier, out.model.as_str(), out.effort.as_deref()), (Some(ModelTier::Intermediate), "", Some("medium")));
}

#[test]
fn cheaper_choices_are_never_raised_to_the_cap() {
    let config = capped(ModelTier::Advanced, "high");
    let by_tier = config.constrain(&Agent::ember(), None, choice(Some(ModelTier::Basic), "", Some("low")));
    assert_eq!((by_tier.tier, by_tier.effort.as_deref()), (Some(ModelTier::Basic), Some("low")));
    let by_model = config.constrain(&Agent::ember(), Some(ModelTier::Basic), choice(None, "haiku", None));
    assert_eq!(by_model.model, "haiku");
}

#[test]
fn explicit_model_of_unknown_tier_is_replaced_by_the_cap() {
    let config = capped(ModelTier::Basic, "low");
    let out = config.constrain(&Agent::ember(), None, choice(None, "modelo-desconhecido", None));
    assert_eq!((out.tier, out.model.as_str(), out.effort.as_deref()), (Some(ModelTier::Basic), "", Some("low")));
}

#[test]
fn exempt_agent_and_agent_rule_override_the_global_cap() {
    let mut config = capped(ModelTier::Basic, "low");
    config.agents.insert("ember".into(), AgentEconomy { exempt: true, ..AgentEconomy::default() });
    let exempt = config.constrain(&Agent::ember(), None, choice(Some(ModelTier::Advanced), "", Some("high")));
    assert_eq!((exempt.tier, exempt.effort.as_deref()), (Some(ModelTier::Advanced), Some("high")));
    config.agents.insert(
        "ember".into(),
        AgentEconomy { exempt: false, tier_cap: Some(ModelTier::Intermediate), effort_cap: None },
    );
    let own = config.constrain(&Agent::ember(), None, choice(Some(ModelTier::Advanced), "", Some("high")));
    assert_eq!((own.tier, own.effort.as_deref()), (Some(ModelTier::Intermediate), Some("high")));
}

#[test]
fn caps_only_lower_parallelism_and_instances() {
    let config = EconomyConfig { max_parallel: Some(2), max_instances: Some(1), ..EconomyConfig::default() };
    assert_eq!((config.max_parallel_of(5), config.max_parallel_of(1)), (2, 1));
    assert_eq!(config.max_instances_of(4), 1);
    let open = EconomyConfig { max_parallel: None, max_instances: None, ..EconomyConfig::default() };
    assert_eq!((open.max_parallel_of(5), open.max_instances_of(3)), (5, 3));
}

#[test]
fn invalid_values_are_rejected() {
    let mut config = EconomyConfig::default();
    assert!(config.validate().is_ok());
    config.effort_cap = Some("extremo".into());
    assert!(config.validate().is_err());
    config = EconomyConfig { max_instances: Some(0), ..EconomyConfig::default() };
    assert!(config.validate().is_err());
    config = EconomyConfig { memory_context_chars: 100, ..EconomyConfig::default() };
    assert!(config.validate().is_err());
    config = EconomyConfig { worktree_policy: Some("sempre".into()), ..EconomyConfig::default() };
    assert!(config.validate().is_err());
}
