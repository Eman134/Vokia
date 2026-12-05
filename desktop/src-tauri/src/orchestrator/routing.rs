use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{
    Db, DbState, OrchestrationSnapshot, RoutingOutcome, SETTING_ROUTING_TABLE, SETTING_STEP_OVERRIDES,
};
use crate::orchestration::snapshot::ACTION_RETURN;
use crate::providers::ModelTier;
use crate::state::AppState;

use super::economy::{layer_kind, ModelChoice};

const LAYER_KIND_RESEARCH: &str = "pesquisar";
const RESEARCH_REQUEST_PREFIX: &str = "Pedido de pesquisa";
const SIMPLE_MAX_EFFORT: i64 = 2;
const SIMPLE_MAX_FILES: usize = 1;
const COMPLEX_MIN_EFFORT: i64 = 8;
const COMPLEX_MIN_FILES: usize = 6;
const RETURNS_PER_LEVEL: i64 = 2;
const MIN_OUTCOME_CARDS: i64 = 5;
const RETURNED_SHARE_TO_RAISE_PERCENT: i64 = 50;
const EVENT_STEP_ROUTED: &str = "step_routed";
const TIER_AGENT_DEFAULT: &str = "agent";
const TIERS_ASCENDING: [ModelTier; 3] = [ModelTier::Basic, ModelTier::Intermediate, ModelTier::Advanced];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StepClass {
    Research,
    Simple,
    Standard,
    Complex,
}

impl StepClass {
    fn as_str(self) -> &'static str {
        match self {
            StepClass::Research => "research",
            StepClass::Simple => "simple",
            StepClass::Standard => "standard",
            StepClass::Complex => "complex",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RouteReason {
    Research,
    SmallChange,
    Regular,
    Large,
    ReturnedTwice,
    LowFirstApproval,
    UserChoice,
    Advisor,
}

// `tier` vazio deixa o modelo configurado no agente; é o padrão da classe "padrão", que não sabe nada de especial.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RouteRule {
    pub tier: Option<ModelTier>,
    pub effort: Option<String>,
}

impl RouteRule {
    fn new(tier: Option<ModelTier>, effort: Option<&str>) -> Self {
        Self {
            tier,
            effort: effort.map(str::to_string),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingTable {
    pub enabled: bool,
    pub research: RouteRule,
    pub simple: RouteRule,
    pub standard: RouteRule,
    pub complex: RouteRule,
}

impl Default for RoutingTable {
    fn default() -> Self {
        Self {
            enabled: true,
            research: RouteRule::new(Some(ModelTier::Basic), Some("low")),
            simple: RouteRule::new(Some(ModelTier::Basic), Some("low")),
            standard: RouteRule::new(None, None),
            complex: RouteRule::new(Some(ModelTier::Advanced), Some("high")),
        }
    }
}

impl RoutingTable {
    fn rule(&self, class: StepClass) -> &RouteRule {
        match class {
            StepClass::Research => &self.research,
            StepClass::Simple => &self.simple,
            StepClass::Standard => &self.standard,
            StepClass::Complex => &self.complex,
        }
    }

    pub fn load(db: &Db) -> Self {
        db.load_settings()
            .ok()
            .and_then(|settings| settings.get(SETTING_ROUTING_TABLE).cloned())
            .and_then(|raw| serde_json::from_str(&raw).ok())
            .unwrap_or_default()
    }
}

pub struct StepFacts {
    pub is_research: bool,
    pub effort: Option<i64>,
    pub files: usize,
    pub returns: i64,
}

pub fn classify(facts: &StepFacts) -> (StepClass, RouteReason) {
    if facts.is_research {
        return (StepClass::Research, RouteReason::Research);
    }
    if facts.effort.is_some_and(|effort| effort >= COMPLEX_MIN_EFFORT) || facts.files >= COMPLEX_MIN_FILES {
        return (StepClass::Complex, RouteReason::Large);
    }
    if facts.effort.is_some_and(|effort| effort <= SIMPLE_MAX_EFFORT) && facts.files <= SIMPLE_MAX_FILES {
        return (StepClass::Simple, RouteReason::SmallChange);
    }
    (StepClass::Standard, RouteReason::Regular)
}

fn raised(tier: ModelTier, levels: i64) -> ModelTier {
    let current = TIERS_ASCENDING.iter().position(|item| *item == tier).unwrap_or(0);
    let target = (current as i64 + levels).clamp(0, TIERS_ASCENDING.len() as i64 - 1);
    TIERS_ASCENDING[target as usize]
}

pub(crate) fn tier_key(tier: Option<ModelTier>) -> &'static str {
    match tier {
        None => TIER_AGENT_DEFAULT,
        Some(ModelTier::Basic) => "basic",
        Some(ModelTier::Intermediate) => "intermediate",
        Some(ModelTier::Advanced) => "advanced",
    }
}

// O nível que mais devolveu cards nesta classe sobe um passo: poucos cards ainda não dizem nada.
fn history_raises(outcomes: &[RoutingOutcome], class: StepClass, tier: Option<ModelTier>) -> bool {
    outcomes
        .iter()
        .find(|outcome| outcome.class == class.as_str() && outcome.tier == tier_key(tier))
        .is_some_and(|outcome| {
            outcome.cards >= MIN_OUTCOME_CARDS
                && outcome.returned * 100 >= outcome.cards * RETURNED_SHARE_TO_RAISE_PERCENT
        })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OverrideSource {
    User,
    Advisor,
}

// Nível e esforço fixados numa etapa. Do usuário (ou aceito por ele), passa pelo teto do Econômico; do Advisor em automático, não.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepOverride {
    pub tier: Option<ModelTier>,
    pub effort: Option<String>,
    pub source: OverrideSource,
}

impl StepOverride {
    pub fn is_empty(&self) -> bool {
        self.tier.is_none() && self.effort.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct StepRoute {
    pub class: StepClass,
    pub tier: Option<ModelTier>,
    pub effort: Option<String>,
    pub reasons: Vec<RouteReason>,
    pub user_chosen: bool,
}

impl StepRoute {
    // Pesquisa e etapa simples sem nível subido aceitam um modelo grátis do provedor, se ele tiver.
    pub fn prefers_free_model(&self) -> bool {
        !self.user_chosen
            && matches!(self.class, StepClass::Research | StepClass::Simple)
            && self.tier == Some(ModelTier::Basic)
    }

    pub fn apply(&self, choice: ModelChoice) -> ModelChoice {
        if self.tier.is_none() && self.effort.is_none() {
            return choice;
        }
        ModelChoice {
            tier: self.tier.or(choice.tier),
            model: if self.tier.is_some() { String::new() } else { choice.model },
            effort: self.effort.clone().or(choice.effort),
        }
    }
}

// Escolha do usuário > classe da etapa (+ devoluções e histórico). O teto do modo econômico entra depois, em `economy::constrain`.
pub fn decide(
    table: &RoutingTable,
    facts: &StepFacts,
    outcomes: &[RoutingOutcome],
    step_override: Option<&StepOverride>,
) -> StepRoute {
    let (class, class_reason) = classify(facts);
    let rule = table.rule(class);
    if let Some(chosen) = step_override.filter(|chosen| !chosen.is_empty()) {
        let by_user = chosen.source == OverrideSource::User;
        return StepRoute {
            class,
            tier: chosen.tier.or(rule.tier),
            effort: chosen.effort.clone().or_else(|| rule.effort.clone()),
            reasons: vec![if by_user { RouteReason::UserChoice } else { RouteReason::Advisor }],
            user_chosen: by_user,
        };
    }
    let mut reasons = vec![class_reason];
    let mut levels = facts.returns / RETURNS_PER_LEVEL;
    if levels > 0 {
        reasons.push(RouteReason::ReturnedTwice);
    }
    if history_raises(outcomes, class, rule.tier) {
        levels += 1;
        reasons.push(RouteReason::LowFirstApproval);
    }
    let tier = if levels > 0 {
        Some(raised(rule.tier.unwrap_or(ModelTier::Intermediate), levels))
    } else {
        rule.tier
    };
    StepRoute {
        class,
        tier,
        effort: rule.effort.clone(),
        reasons,
        user_chosen: false,
    }
}

type StepKey = (i64, String, String);

#[derive(Default)]
pub struct RoutingState {
    last_routed: Mutex<HashMap<StepKey, (StepClass, Option<ModelTier>)>>,
}

fn key_of(project_id: i64, item_id: &str, agent: &Agent) -> StepKey {
    (project_id, item_id.to_string(), agent.as_str().to_string())
}

fn override_key(project_id: i64, item_id: &str, agent: &Agent) -> String {
    format!("{project_id}|{item_id}|{}", agent.as_str())
}

fn load_overrides(db: &Db) -> HashMap<String, StepOverride> {
    db.load_settings()
        .ok()
        .and_then(|settings| settings.get(SETTING_STEP_OVERRIDES).cloned())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

// Persistido: a escolha sobrevive a reinício e vale até a etapa voltar ao automático (override vazio).
pub(crate) fn set_override(
    db: &Db,
    project_id: i64,
    item_id: &str,
    agent: &Agent,
    step_override: Option<StepOverride>,
) -> Result<(), String> {
    let mut overrides = load_overrides(db);
    let key = override_key(project_id, item_id, agent);
    match step_override.filter(|chosen| !chosen.is_empty()) {
        Some(chosen) => overrides.insert(key, chosen),
        None => overrides.remove(&key),
    };
    let raw = serde_json::to_string(&overrides).map_err(|error| error.to_string())?;
    db.save_setting(SETTING_STEP_OVERRIDES, &raw)
        .map_err(|error| error.to_string())
}

fn override_of(db: &Db, project_id: i64, item_id: &str, agent: &Agent) -> Option<StepOverride> {
    load_overrides(db).remove(&override_key(project_id, item_id, agent))
}

impl RoutingState {
    // Só uma troca de classe ou de nível vira evento gravado: a contagem por card não cresce a cada turno.
    fn changed(&self, key: StepKey, class: StepClass, tier: Option<ModelTier>) -> bool {
        self.last_routed
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key, (class, tier))
            != Some((class, tier))
    }
}

fn facts_for(
    db: &Db,
    snapshot: Option<&OrchestrationSnapshot>,
    project_id: i64,
    item_id: &str,
    request: &str,
    agent: &Agent,
) -> Option<StepFacts> {
    let backlog = db.list_backlog(project_id).ok()?;
    let card = backlog.items.iter().find(|item| item.id == item_id)?;
    let mut files: Vec<&String> = card.micro.iter().flat_map(|micro| &micro.script.files).collect();
    files.sort();
    files.dedup();
    Some(StepFacts {
        is_research: layer_kind(snapshot, agent) == Some(LAYER_KIND_RESEARCH)
            || request.starts_with(RESEARCH_REQUEST_PREFIX),
        effort: card.effort,
        files: files.len(),
        returns: db.count_item_returns(project_id, item_id, ACTION_RETURN).unwrap_or(0),
    })
}

// Só há rota para etapa de um card: conversa solta e triagem seguem o modelo configurado no agente.
pub(crate) fn route_step(
    app: &AppHandle,
    state: &AppState,
    snapshot: Option<&OrchestrationSnapshot>,
    project_id: i64,
    item_id: Option<&str>,
    request: &str,
    agent: &Agent,
) -> Option<StepRoute> {
    let item_id = item_id?;
    let db_state = app.state::<DbState>();
    let db = db_state.db()?;
    let table = RoutingTable::load(db);
    if !table.enabled {
        return None;
    }
    let facts = facts_for(db, snapshot, project_id, item_id, request, agent)?;
    let outcomes = db.routing_outcomes(ACTION_RETURN).unwrap_or_default();
    let step_override = override_of(db, project_id, item_id, agent);
    let route = decide(&table, &facts, &outcomes, step_override.as_ref());
    if state.routing.changed(key_of(project_id, item_id, agent), route.class, route.tier) {
        let payload = serde_json::json!({
            "class": route.class.as_str(),
            "tier": tier_key(route.tier),
            "userChosen": route.user_chosen,
        });
        let now_ms = super::emit::now_millis().map_or(0, |ms| ms as i64);
        let _ = db.record_orchestration_event(
            project_id,
            EVENT_STEP_ROUTED,
            Some(agent.as_str()),
            Some(item_id),
            &payload.to_string(),
            now_ms,
        );
    }
    Some(route)
}

#[cfg(test)]
mod override_tests {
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
}
