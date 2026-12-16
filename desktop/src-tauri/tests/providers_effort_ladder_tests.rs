use super::effort::{nearest_supported_effort, normalize_reasoning_effort};

fn levels(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| value.to_string()).collect()
}

#[test]
fn supported_level_is_kept() {
    assert_eq!(nearest_supported_effort("high", &levels(&["low", "high"])).as_deref(), Some("high"));
}

#[test]
fn unsupported_level_falls_to_nearest_and_ties_go_lower() {
    let provider = levels(&["low", "medium", "high"]);
    assert_eq!(nearest_supported_effort("max", &provider).as_deref(), Some("high"));
    assert_eq!(nearest_supported_effort("xhigh", &provider).as_deref(), Some("high"));
    let sparse = levels(&["low", "high"]);
    assert_eq!(nearest_supported_effort("medium", &sparse).as_deref(), Some("low"));
}

#[test]
fn xhigh_is_not_collapsed_into_max() {
    assert_eq!(normalize_reasoning_effort(Some("xhigh")).as_deref(), Some("xhigh"));
}

#[test]
fn unknown_level_is_dropped_instead_of_guessed() {
    assert_eq!(nearest_supported_effort("turbo", &levels(&["low", "high"])), None);
}
