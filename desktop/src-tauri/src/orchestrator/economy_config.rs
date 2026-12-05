use std::collections::HashMap;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::agents::{replica_of, Agent};
use crate::providers::ModelTier;

use super::economy::ModelChoice;

pub const NORMAL_MEMORY_CONTEXT_CHARS: usize = 2200;
const MIN_MEMORY_CONTEXT_CHARS: usize = 400;
const WORKTREE_PARALLEL_ONLY: &str = "paralelo";
const WORKTREE_NEVER: &str = "nunca";
const WORKTREE_OVERRIDES: [&str; 2] = [WORKTREE_PARALLEL_ONLY, WORKTREE_NEVER];
const EFFORTS_ASCENDING: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

fn tier_rank(tier: ModelTier) -> u8 {
    match tier {
        ModelTier::Basic => 0,
        ModelTier::Intermediate => 1,
        ModelTier::Advanced => 2,
    }
}

pub fn is_effort(effort: &str) -> bool {
    effort_rank(effort).is_some()
}

fn effort_rank(effort: &str) -> Option<usize> {
    EFFORTS_ASCENDING.iter().position(|known| *known == effort)
}

// Exceção por agente: isento ignora o modo; sem isenção, os tetos do agente trocam os globais (vazio = sem teto naquele eixo).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentEconomy {
    pub exempt: bool,
    pub tier_cap: Option<ModelTier>,
    pub effort_cap: Option<String>,
}

// Tudo que o modo Econômico muda, sem depender de papel ou camada: vale para o time que a pessoa montou.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct EconomyConfig {
    pub tier_cap: Option<ModelTier>,
    pub effort_cap: Option<String>,
    pub agents: HashMap<String, AgentEconomy>,
    pub max_parallel: Option<i64>,
    pub max_instances: Option<i64>,
    pub turn_gap_secs: u64,
    pub memory_context_chars: usize,
    // Vazio mantém a política do mapa; "paralelo" ou "nunca" a substitui enquanto o Econômico estiver ativo.
    pub worktree_policy: Option<String>,
}

impl Default for EconomyConfig {
    fn default() -> Self {
        Self {
            tier_cap: Some(ModelTier::Intermediate),
            effort_cap: Some("medium".to_string()),
            agents: HashMap::new(),
            max_parallel: Some(2),
            max_instances: Some(2),
            turn_gap_secs: 2,
            memory_context_chars: 1200,
            worktree_policy: None,
        }
    }
}

impl EconomyConfig {
    pub fn validate(&self) -> Result<(), String> {
        let efforts = self
            .effort_cap
            .iter()
            .chain(self.agents.values().filter_map(|rule| rule.effort_cap.as_ref()));
        for effort in efforts {
            if effort_rank(effort).is_none() {
                return Err(format!("Esforço inválido no modo Econômico: {effort}."));
            }
        }
        if self.max_parallel.is_some_and(|value| value < 1) || self.max_instances.is_some_and(|value| value < 1) {
            return Err("Paralelismo e instâncias do modo Econômico começam em 1.".to_string());
        }
        if self.memory_context_chars < MIN_MEMORY_CONTEXT_CHARS || self.memory_context_chars > NORMAL_MEMORY_CONTEXT_CHARS {
            return Err(format!(
                "O contexto de memória do modo Econômico fica entre {MIN_MEMORY_CONTEXT_CHARS} e {NORMAL_MEMORY_CONTEXT_CHARS} caracteres."
            ));
        }
        if self
            .worktree_policy
            .as_deref()
            .is_some_and(|policy| !WORKTREE_OVERRIDES.contains(&policy))
        {
            return Err("A política de worktree do modo Econômico aceita apenas paralelo ou nunca.".to_string());
        }
        Ok(())
    }

    pub fn turn_gap(&self) -> Duration {
        Duration::from_secs(self.turn_gap_secs)
    }

    pub fn max_parallel_of(&self, configured: i64) -> i64 {
        self.max_parallel.map_or(configured, |cap| configured.min(cap)).max(1)
    }

    pub fn max_instances_of(&self, configured: i64) -> i64 {
        self.max_instances.map_or(configured, |cap| configured.min(cap)).max(1)
    }

    fn rule_for(&self, agent: &Agent) -> Option<&AgentEconomy> {
        let id = agent.as_str();
        self.agents.get(replica_of(id).map_or(id, |(base, _)| base))
    }

    // Teto de nível e de esforço: o que já é mais barato que o teto fica; `explicit_tier` é o nível do modelo escrito à mão, se o provedor o conhece.
    pub fn constrain(
        &self,
        agent: &Agent,
        explicit_tier: Option<ModelTier>,
        choice: ModelChoice,
    ) -> ModelChoice {
        let (tier_cap, effort_cap) = match self.rule_for(agent) {
            Some(rule) if rule.exempt => return choice,
            Some(rule) => (rule.tier_cap, rule.effort_cap.as_deref()),
            None => (self.tier_cap, self.effort_cap.as_deref()),
        };
        let (tier, model) = match tier_cap {
            None => (choice.tier, choice.model),
            Some(cap) => {
                let current = if choice.model.trim().is_empty() { choice.tier } else { explicit_tier };
                if current.is_some_and(|tier| tier_rank(tier) <= tier_rank(cap)) {
                    (choice.tier, choice.model)
                } else {
                    (Some(cap), String::new())
                }
            }
        };
        let effort = match (effort_cap, choice.effort) {
            (None, effort) => effort,
            (Some(cap), Some(current)) => {
                let within = matches!((effort_rank(&current), effort_rank(cap)), (Some(now), Some(limit)) if now <= limit);
                Some(if within { current } else { cap.to_string() })
            }
            (Some(cap), None) => Some(cap.to_string()),
        };
        ModelChoice { tier, model, effort }
    }
}

#[cfg(test)]
mod tests {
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
}
