use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{
    DbState, ECONOMY_AUTO_OFF, ECONOMY_AUTO_ON, ECONOMY_LEVEL_ECONOMIC, ECONOMY_LEVEL_NORMAL,
    OrchestrationSnapshot, SETTING_ECONOMY_AUTO, SETTING_ECONOMY_ENGAGED_BY_AUTO,
    SETTING_ECONOMY_CONFIG, SETTING_ECONOMY_LEVEL,
};
use crate::events::{DecisionKind, VokiaEvent};
use crate::i18n::{locale_from_app, tr, Locale};
use crate::mcp::SlotDecision;
use crate::orchestration::snapshot::placement_of;
use crate::providers::ModelTier;
use crate::state::AppState;
use crate::usage::{ProviderPlanUsage, DEFAULT_WARN_THRESHOLD};

use super::economy_config::{EconomyConfig, NORMAL_MEMORY_CONTEXT_CHARS};
use super::emit::emit;
use super::error::FlowError;
use super::routing::StepRoute;
use super::turns::open_decision;

pub(crate) const ECONOMY_DECISION_REQUEST: &str = "economy-auto-activation";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EconomyLevel {
    #[default]
    Normal,
    Economic,
}

impl EconomyLevel {
    pub fn as_setting(self) -> &'static str {
        match self {
            EconomyLevel::Normal => ECONOMY_LEVEL_NORMAL,
            EconomyLevel::Economic => ECONOMY_LEVEL_ECONOMIC,
        }
    }

    pub fn from_setting(value: &str) -> Self {
        if value == ECONOMY_LEVEL_ECONOMIC {
            EconomyLevel::Economic
        } else {
            EconomyLevel::Normal
        }
    }
}

pub(crate) fn layer_kind<'a>(
    snapshot: Option<&'a OrchestrationSnapshot>,
    agent: &Agent,
) -> Option<&'a str> {
    let snapshot = snapshot?;
    let placement = placement_of(snapshot, agent)?;
    snapshot
        .layers
        .iter()
        .find(|layer| layer.id == placement.layer_id)
        .map(|layer| layer.kind.as_str())
}

pub(crate) struct ModelChoice {
    pub tier: Option<ModelTier>,
    pub model: String,
    pub effort: Option<String>,
}

// Único leitor do teto de ramos paralelos: o modo econômico reduz o valor do mapa sem editá-lo.
pub(crate) fn max_parallel_of(
    state: &AppState,
    snapshot: Option<&OrchestrationSnapshot>,
) -> i64 {
    snapshot.map_or(1, |snapshot| {
        state.economy.max_parallel_of(snapshot.settings.max_parallel)
    })
}

#[derive(Default)]
pub(crate) struct ModelPolicy {
    pub agent: Option<Agent>,
    pub route: Option<StepRoute>,
}

#[derive(Default)]
struct Runtime {
    level: EconomyLevel,
    config: EconomyConfig,
    engaged_by_auto: bool,
    asked_windows: HashSet<String>,
    last_turn_end: HashMap<String, Instant>,
}

#[derive(Default)]
pub struct EconomyState {
    inner: Mutex<Runtime>,
}

impl EconomyState {
    fn runtime(&self) -> std::sync::MutexGuard<'_, Runtime> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn level(&self) -> EconomyLevel {
        self.runtime().level
    }

    pub fn engaged_by_auto(&self) -> bool {
        self.runtime().engaged_by_auto
    }

    pub fn config(&self) -> EconomyConfig {
        self.runtime().config.clone()
    }

    pub fn set_config(&self, config: EconomyConfig) {
        self.runtime().config = config;
    }

    // Só o nível Econômico aplica a configuração; em Normal nada muda.
    fn with_active<T>(&self, normal: T, economic: impl FnOnce(&EconomyConfig) -> T) -> T {
        let runtime = self.runtime();
        match runtime.level {
            EconomyLevel::Normal => normal,
            EconomyLevel::Economic => economic(&runtime.config),
        }
    }

    pub fn constrain(&self, agent: Option<&Agent>, explicit_tier: Option<ModelTier>, choice: ModelChoice) -> ModelChoice {
        let Some(agent) = agent else {
            return choice;
        };
        let level = self.runtime().level;
        match level {
            EconomyLevel::Normal => choice,
            EconomyLevel::Economic => self.runtime().config.constrain(agent, explicit_tier, choice),
        }
    }

    pub fn max_parallel_of(&self, configured: i64) -> i64 {
        self.with_active(configured, |config| config.max_parallel_of(configured))
    }

    pub fn max_instances_of(&self, configured: i64) -> i64 {
        self.with_active(configured, |config| config.max_instances_of(configured))
    }

    pub fn memory_context_chars(&self) -> usize {
        self.with_active(NORMAL_MEMORY_CONTEXT_CHARS, |config| config.memory_context_chars)
    }

    pub fn worktree_policy(&self, configured: &str) -> String {
        self.with_active(configured.to_string(), |config| {
            config.worktree_policy.clone().unwrap_or_else(|| configured.to_string())
        })
    }

    pub fn restore(&self, level: EconomyLevel, engaged_by_auto: bool) {
        let mut runtime = self.runtime();
        runtime.level = level;
        runtime.engaged_by_auto = engaged_by_auto;
    }

    fn set(&self, level: EconomyLevel, engaged_by_auto: bool) -> bool {
        let mut runtime = self.runtime();
        let changed = runtime.level != level;
        runtime.level = level;
        runtime.engaged_by_auto = engaged_by_auto;
        changed
    }

    // Primeira vez que a janela de cota é vista acima do limiar: ignorar uma pergunta não a repete a cada leitura.
    fn first_ask_for(&self, window_key: String) -> bool {
        self.runtime().asked_windows.insert(window_key)
    }

    pub fn mark_turn_end(&self, agent: &Agent) {
        self.runtime()
            .last_turn_end
            .insert(agent.as_str().to_string(), Instant::now());
    }

    // Quanto falta para o agente poder abrir o próximo turno; o chamador dorme fora de qualquer trava.
    pub fn pace_wait(&self, agent: &Agent) -> Duration {
        let runtime = self.runtime();
        let gap = match runtime.level {
            EconomyLevel::Normal => Duration::ZERO,
            EconomyLevel::Economic => runtime.config.turn_gap(),
        };
        runtime
            .last_turn_end
            .get(agent.as_str())
            .map_or(Duration::ZERO, |ended| gap.saturating_sub(ended.elapsed()))
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EconomyStatus {
    pub level: EconomyLevel,
    pub auto: String,
    pub engaged_by_auto: bool,
}

pub(crate) fn load_state(app: &AppHandle) {
    let Some(state) = app.try_state::<AppState>() else {
        return;
    };
    let Some(settings) = app
        .state::<DbState>()
        .db()
        .and_then(|db| db.load_settings().ok())
    else {
        return;
    };
    let level = settings
        .get(SETTING_ECONOMY_LEVEL)
        .map_or(EconomyLevel::Normal, |value| EconomyLevel::from_setting(value));
    let engaged = settings
        .get(SETTING_ECONOMY_ENGAGED_BY_AUTO)
        .is_some_and(|value| value == "true");
    state.economy.restore(level, engaged);
    state.economy.set_config(config_from(&settings));
}

fn config_from(settings: &HashMap<String, String>) -> EconomyConfig {
    settings
        .get(SETTING_ECONOMY_CONFIG)
        .and_then(|raw| serde_json::from_str::<EconomyConfig>(raw).ok())
        .filter(|config| config.validate().is_ok())
        .unwrap_or_default()
}

pub(crate) fn save_config(app: &AppHandle, config: EconomyConfig) -> Result<EconomyConfig, String> {
    config.validate()?;
    let raw = serde_json::to_string(&config).map_err(|error| error.to_string())?;
    let db = app.state::<DbState>();
    db.require()
        .map_err(|error| error.to_string())?
        .save_setting(SETTING_ECONOMY_CONFIG, &raw)
        .map_err(|error| error.to_string())?;
    app.state::<AppState>().economy.set_config(config.clone());
    Ok(config)
}

pub(crate) fn status(app: &AppHandle) -> Result<EconomyStatus, String> {
    let state = app.state::<AppState>();
    Ok(EconomyStatus {
        level: state.economy.level(),
        auto: auto_mode(app),
        engaged_by_auto: state.economy.engaged_by_auto(),
    })
}

fn auto_mode(app: &AppHandle) -> String {
    app.state::<DbState>()
        .db()
        .and_then(|db| db.load_settings().ok())
        .and_then(|settings| settings.get(SETTING_ECONOMY_AUTO).cloned())
        .unwrap_or_default()
}

// `by_auto` marca que o app ligou sozinho: só então o nível volta a Normal quando a cota renova.
pub(crate) fn apply_level(
    app: &AppHandle,
    level: EconomyLevel,
    by_auto: bool,
) -> Result<(), String> {
    let state = app.state::<AppState>();
    let engaged = by_auto && level == EconomyLevel::Economic;
    let db = app.state::<DbState>();
    let db = db.require().map_err(|error| error.to_string())?;
    db.save_setting(SETTING_ECONOMY_LEVEL, level.as_setting())
        .map_err(|error| error.to_string())?;
    db.save_setting(SETTING_ECONOMY_ENGAGED_BY_AUTO, if engaged { "true" } else { "false" })
        .map_err(|error| error.to_string())?;
    if state.economy.set(level, engaged) {
        emit(
            app,
            VokiaEvent::EconomyLevelChanged {
                level,
                auto: by_auto,
            },
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(())
}

const ANSWER_NOW: [&str; 2] = ["Ativar agora", "Turn on now"];
const ANSWER_ALWAYS: [&str; 2] = ["Ativação automática", "Automatic activation"];
const ANSWER_IGNORE: [&str; 2] = ["Ignorar por agora", "Ignore for now"];

fn answer_options(locale: Locale) -> Vec<String> {
    let index = usize::from(matches!(locale, Locale::EnUs));
    vec![
        ANSWER_NOW[index].to_string(),
        ANSWER_ALWAYS[index].to_string(),
        ANSWER_IGNORE[index].to_string(),
    ]
}

pub(crate) fn is_economy_decision(request: &str) -> bool {
    request == ECONOMY_DECISION_REQUEST
}

// Resposta que não é reconhecida conta como "ignorar": na dúvida, nada muda.
pub(crate) fn apply_answer(app: &AppHandle, answer: &str) -> Result<(), FlowError> {
    let answer = answer.trim();
    let is = |options: [&str; 2]| options.contains(&answer);
    if is(ANSWER_ALWAYS) {
        let db_state = app.state::<DbState>();
        db_state
            .require()?
            .save_setting(SETTING_ECONOMY_AUTO, ECONOMY_AUTO_ON)
            .map_err(FlowError::Settings)?;
    }
    if is(ANSWER_NOW) || is(ANSWER_ALWAYS) {
        apply_level(app, EconomyLevel::Economic, true).map_err(FlowError::DatabaseUnavailable)?;
    }
    Ok(())
}

fn has_open_decision(state: &AppState) -> bool {
    state
        .decisions
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .values()
        .any(|decision| is_economy_decision(&decision.request))
}

fn is_above_warn(usage: &ProviderPlanUsage, now_ms: u64) -> bool {
    usage
        .all_windows()
        .into_iter()
        .any(|window| !window.is_expired(now_ms) && (window.rejected || window.percent >= DEFAULT_WARN_THRESHOLD))
}

fn window_key(usage: &ProviderPlanUsage, now_ms: u64) -> String {
    let resets_at = usage
        .all_windows()
        .into_iter()
        .filter(|window| !window.is_expired(now_ms))
        .max_by_key(|window| window.percent)
        .map_or(0, |window| window.resets_at);
    format!("{}:{resets_at}", usage.provider_id)
}

// Chamado a cada leitura de cota: liga o Econômico ao cruzar o limiar de aviso e desliga quando todos os provedores voltam abaixo.
pub(crate) fn on_provider_usage(
    app: &AppHandle,
    state: &AppState,
    usage: &ProviderPlanUsage,
    agent: &Agent,
    project_id: i64,
) {
    let now_ms = super::emit::now_millis().unwrap_or(0);
    let auto = auto_mode(app);
    if auto == ECONOMY_AUTO_OFF {
        return;
    }
    match state.economy.level() {
        EconomyLevel::Normal if is_above_warn(usage, now_ms) => {
            if auto == ECONOMY_AUTO_ON {
                let _ = apply_level(app, EconomyLevel::Economic, true);
            } else {
                ask_activation(app, state, usage, agent, project_id, now_ms);
            }
        }
        EconomyLevel::Economic if state.economy.engaged_by_auto() => {
            let providers = state.usage.snapshot(None, now_ms).providers;
            if !providers.iter().any(|entry| is_above_warn(entry, now_ms)) {
                let _ = apply_level(app, EconomyLevel::Normal, true);
            }
        }
        _ => {}
    }
}

fn ask_activation(
    app: &AppHandle,
    state: &AppState,
    usage: &ProviderPlanUsage,
    agent: &Agent,
    project_id: i64,
    now_ms: u64,
) {
    if has_open_decision(state) || !state.economy.first_ask_for(window_key(usage, now_ms)) {
        return;
    }
    let locale = locale_from_app(app);
    let _ = open_decision(
        app,
        state,
        agent,
        project_id,
        None,
        ECONOMY_DECISION_REQUEST,
        SlotDecision {
            kind: DecisionKind::Escolha,
            title: tr(
                locale,
                "Ativar o modo Econômico?",
                "Turn on Economy mode?",
            )
            .to_string(),
            detail: tr(
                locale,
                "A cota de um provedor passou do limite de aviso. No modo Econômico os agentes passam a respeitar os tetos que você definir (modelo, raciocínio, paralelismo, instâncias, worktree e contexto). Ele vale para o app inteiro e volta a Normal quando a cota renova. Você também pode mudar isso em Configurações › Uso e limites.",
                "A provider quota went past the warning limit. In Economy mode agents follow the limits you set (model, reasoning, parallelism, instances, worktree and context). It applies to the whole app and goes back to Normal when the quota renews. You can also change this in Settings › Usage and limits.",
            )
            .to_string(),
            options: answer_options(locale),
            questions: Vec::new(),
        },
    );
}
