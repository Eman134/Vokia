use super::config::ProviderConfig;
use super::model::ModelGroupingMode;

pub(super) const ANTIGRAVITY_ID: &str = "antigravity";
const ANTIGRAVITY_OLD_LABEL: &str = "Antigravity";

fn sync<T: PartialEq + Copy>(target: &mut T, seed: T) -> bool {
    if *target == seed {
        return false;
    }
    *target = seed;
    true
}

fn fill<T: Clone>(target: &mut Option<T>, seed: &Option<T>) -> bool {
    if target.is_some() || seed.is_none() {
        return false;
    }
    *target = seed.clone();
    true
}

fn fill_list<T: Clone>(target: &mut Vec<T>, seed: &[T]) -> bool {
    if !target.is_empty() || seed.is_empty() {
        return false;
    }
    *target = seed.to_vec();
    true
}

impl ProviderConfig {
    pub(super) fn merge_rate_limit_patterns(&mut self, defaults: &[String]) -> bool {
        let mut changed = false;
        for pattern in defaults {
            if !self.rate_limit_patterns.contains(pattern) {
                self.rate_limit_patterns.push(pattern.clone());
                changed = true;
            }
        }
        changed
    }

    // Protocolo e transporte seguem sempre o preset; o resto só preenche o que o usuário deixou vazio.
    pub(super) fn upgrade_from_seed(&mut self, seed: &ProviderConfig, declares_web_search: bool) -> bool {
        let mut changed = sync(&mut self.protocol, seed.protocol);
        changed |= sync(&mut self.supports_mcp, seed.supports_mcp);
        changed |= sync(&mut self.tool_transport, seed.tool_transport);
        if !declares_web_search {
            changed |= sync(&mut self.has_native_web_search, seed.has_native_web_search);
        }
        if self.id == ANTIGRAVITY_ID && self.label.eq_ignore_ascii_case(ANTIGRAVITY_OLD_LABEL) {
            self.label = seed.label.clone();
            changed = true;
        }
        changed |= fill(&mut self.discovery, &seed.discovery);
        changed |= fill(&mut self.effort, &seed.effort);
        changed |= fill(&mut self.auth_probe, &seed.auth_probe);
        changed |= fill_list(&mut self.auth_flows, &seed.auth_flows);
        changed |= fill(&mut self.logout, &seed.logout);
        changed |= fill_list(&mut self.env_presets, &seed.env_presets);
        changed |= fill(&mut self.auth_diagnostics, &seed.auth_diagnostics);
        changed |= fill(&mut self.install_hint, &seed.install_hint);
        changed |= fill(&mut self.connect_hint, &seed.connect_hint);
        changed |= fill(&mut self.badge_code, &seed.badge_code);
        changed |= fill(&mut self.display_order, &seed.display_order);
        if self.model_grouping == ModelGroupingMode::Flat {
            changed |= sync(&mut self.model_grouping, seed.model_grouping);
        }
        changed
    }
}
