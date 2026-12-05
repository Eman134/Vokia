use super::*;

fn facts() -> StepFacts {
    StepFacts { is_research: false, effort: Some(1), files: 0, returns: 0 }
}

fn chosen(tier: Option<ModelTier>, effort: Option<&str>, source: OverrideSource) -> StepOverride {
    StepOverride { tier, effort: effort.map(str::to_string), source }
}

#[test]
fn user_override_sets_tier_and_effort_and_skips_the_economy_cap() {
    let route = decide(&RoutingTable::default(), &facts(), &[], Some(&chosen(Some(ModelTier::Advanced), Some("max"), OverrideSource::User)));
    assert_eq!((route.tier, route.effort.as_deref(), route.user_chosen), (Some(ModelTier::Advanced), Some("max"), true));
    assert_eq!(route.reasons, vec![RouteReason::UserChoice]);
}

#[test]
fn advisor_override_is_not_user_chosen_so_the_cap_still_applies() {
    let route = decide(&RoutingTable::default(), &facts(), &[], Some(&chosen(Some(ModelTier::Advanced), Some("high"), OverrideSource::Advisor)));
    assert!(!route.user_chosen);
    assert_eq!(route.reasons, vec![RouteReason::Advisor]);
}

#[test]
fn override_with_one_axis_keeps_the_class_rule_for_the_other() {
    let only_effort = decide(&RoutingTable::default(), &facts(), &[], Some(&chosen(None, Some("high"), OverrideSource::User)));
    assert_eq!((only_effort.tier, only_effort.effort.as_deref()), (Some(ModelTier::Basic), Some("high")));
    let only_tier = decide(&RoutingTable::default(), &facts(), &[], Some(&chosen(Some(ModelTier::Intermediate), None, OverrideSource::User)));
    assert_eq!((only_tier.tier, only_tier.effort.as_deref()), (Some(ModelTier::Intermediate), Some("low")));
}

#[test]
fn empty_override_falls_back_to_automatic_routing() {
    let route = decide(&RoutingTable::default(), &facts(), &[], Some(&chosen(None, None, OverrideSource::User)));
    assert!(!route.user_chosen);
    assert_eq!(route.reasons, vec![RouteReason::SmallChange]);
}
