use std::collections::HashMap;
use std::fs;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::DbState;
use crate::i18n::{self, locale_from_app, Locale};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionBool {
    pub value: bool,
    pub confidence: f32,
    pub reasons: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionScore {
    pub score: u8,
    pub max_score: u8,
    pub confidence: f32,
    pub issues: Vec<String>,
    pub suggestions: Vec<String>,
    pub model_name: String,
    pub samples_learned: u64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingCandidate {
    pub id: String,
    pub name: String,
    pub role: String,
    #[serde(default)]
    pub instructions: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingScore {
    pub agent_id: String,
    pub score: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoutingDecision {
    pub agent_id: Option<String>,
    pub confidence: f32,
    pub scores: Vec<RoutingScore>,
    pub model_name: String,
    pub samples_learned: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionModelSnapshot {
    pub model_name: String,
    pub version: u32,
    pub weights: HashMap<String, f32>,
    #[serde(default)]
    pub routing_weights: HashMap<String, HashMap<String, f32>>,
    pub samples_learned: u64,
    pub graph_signals_used: u64,
}

/// Estado em memória do modelo auto-evolutivo **Vokia Decision**.
/// Os pesos são ajustados continuamente via aprendizado incremental (online learning)
/// a partir dos resultados reais de prompts, planos, delegações e do grafo de memória.
struct SelfImprovingModel {
    weights: HashMap<String, f32>,
    routing_weights: HashMap<String, HashMap<String, f32>>,
    samples_learned: u64,
    graph_signals_used: u64,
}

impl SelfImprovingModel {
    fn new() -> Self {
        let mut weights = HashMap::new();
        weights.insert("len_adequate".to_string(), 0.9);
        weights.insert("has_action".to_string(), 0.95);
        weights.insert("has_scope".to_string(), 1.05);
        weights.insert("has_criteria".to_string(), 1.0);
        weights.insert("has_structure".to_string(), 0.95);
        Self {
            weights,
            routing_weights: HashMap::new(),
            samples_learned: 0,
            graph_signals_used: 0,
        }
    }

    fn snapshot(&self) -> DecisionModelSnapshot {
        DecisionModelSnapshot {
            model_name: "Vokia Decision".to_string(),
            version: 1,
            weights: self.weights.clone(),
            routing_weights: self.routing_weights.clone(),
            samples_learned: self.samples_learned,
            graph_signals_used: self.graph_signals_used,
        }
    }

    fn apply_snapshot(&mut self, snap: DecisionModelSnapshot) {
        for (k, v) in snap.weights {
            self.weights.insert(k, v.clamp(0.1, 2.5));
        }
        for (agent_id, token_map) in snap.routing_weights {
            let entry = self.routing_weights.entry(agent_id).or_default();
            for (tok, w) in token_map {
                entry.insert(tok, w.clamp(0.0, 4.0));
            }
        }
        self.samples_learned = snap.samples_learned;
        self.graph_signals_used = snap.graph_signals_used;
    }

    fn predict(&self, features: &[(&'static str, f32)]) -> (f32, f32) {
        let mut raw = 0.0_f32;
        let mut max_possible = 0.0_f32;
        for (name, val) in features {
            let w = self.weights.get(*name).copied().unwrap_or(0.5);
            raw += w * val;
            max_possible += w;
        }
        let ratio = if max_possible > 0.0 {
            (raw / max_possible).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let confidence = (0.55 + ratio * 0.42).min(0.98);
        (ratio, confidence)
    }

    fn update(&mut self, features: &[(&'static str, f32)], target: f32) {
        let lr = 0.08_f32;
        let (pred, _) = self.predict(features);
        let err = target - pred;
        for (name, val) in features {
            if *val > 0.0 {
                let entry = self.weights.entry((*name).to_string()).or_insert(0.5);
                *entry = (*entry + lr * err * val).clamp(0.1, 2.5);
            }
        }
        self.samples_learned += 1;
    }
}

static VOKIA_DECISION: LazyLock<Mutex<SelfImprovingModel>> =
    LazyLock::new(|| Mutex::new(SelfImprovingModel::new()));

fn lock_decision() -> MutexGuard<'static, SelfImprovingModel> {
    VOKIA_DECISION.lock().unwrap_or_else(PoisonError::into_inner)
}

const ACTION_VERBS: &[&str] = &[
    "criar", "crie", "adicionar", "adicione", "implementar", "implemente", "corrigir", "corrija",
    "arrumar", "arrume", "refatorar", "refatore", "otimizar", "otimize", "remover", "remova",
    "atualizar", "atualize", "validar", "valide", "testar", "teste", "mover", "mova",
    "create", "add", "implement", "fix", "refactor", "optimize", "remove", "update", "test",
];

const SCOPE_HINTS: &[&str] = &[
    ".rs", ".ts", ".tsx", ".vue", ".js", ".mjs", ".py", ".md", ".json", ".sql",
    "src/", "desktop/", "tests/", "arquivo", "função", "funcao", "tabela", "componente",
    "tela", "botão", "botao", "endpoint", "comando", "mcp", "grafo", "worktree", "anexo",
    "file", "function", "table", "component", "screen", "button", "command", "graph", "attachment",
];

const CRITERIA_HINTS: &[&str] = &[
    "critério", "criterio", "pronto", "quando", "deve", "não fazer", "nao fazer",
    "evitar", "sem ", "apenas", "limite", "teste", "cargo", "npm", "validar", "garantir",
    "criteria", "done", "when", "must", "avoid", "without ", "only", "limit", "verify", "ensure",
];

fn contains_any(lower: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| lower.contains(p))
}

fn extract_prompt_features(text: &str) -> Vec<(&'static str, f32)> {
    let trimmed = text.trim();
    let lower = trimmed.to_lowercase();
    let word_count = trimmed.split_whitespace().count();

    vec![
        (
            "len_adequate",
            if word_count >= 5 && trimmed.chars().count() >= 20 { 1.0 } else { 0.0 },
        ),
        (
            "has_action",
            if contains_any(&lower, ACTION_VERBS) { 1.0 } else { 0.0 },
        ),
        (
            "has_scope",
            if contains_any(&lower, SCOPE_HINTS) || trimmed.contains('`') || trimmed.contains('/') {
                1.0
            } else {
                0.0
            },
        ),
        (
            "has_criteria",
            if contains_any(&lower, CRITERIA_HINTS) { 1.0 } else { 0.0 },
        ),
    ]
}

/// Avalia a qualidade de um prompt com o modelo **Vokia Decision** (escala 0..=4).
#[cfg_attr(not(test), allow(dead_code))]
pub fn evaluate_prompt(text: &str) -> DecisionScore {
    evaluate_prompt_with_locale(text, Locale::PtBr)
}

/// Avalia a qualidade de um prompt no idioma informado.
pub fn evaluate_prompt_with_locale(text: &str, locale: Locale) -> DecisionScore {
    let features = extract_prompt_features(text);
    let (ratio, confidence, samples_learned) = {
        let model = lock_decision();
        let (r, c) = model.predict(&features);
        (r, c, model.samples_learned)
    };

    let score = (ratio * 4.0).round().clamp(0.0, 4.0) as u8;
    let mut issues = Vec::new();
    let mut suggestions = Vec::new();

    if features[0].1 == 0.0 {
        issues.push(i18n::text(locale, "decision.prompt.issues.tooShort").to_string());
        suggestions.push(i18n::text(locale, "decision.prompt.suggestions.tooShort").to_string());
    }
    if features[1].1 == 0.0 {
        issues.push(i18n::text(locale, "decision.prompt.issues.missingAction").to_string());
        suggestions.push(i18n::text(locale, "decision.prompt.suggestions.missingAction").to_string());
    }
    if features[2].1 == 0.0 {
        issues.push(i18n::text(locale, "decision.prompt.issues.missingScope").to_string());
        suggestions.push(i18n::text(locale, "decision.prompt.suggestions.missingScope").to_string());
    }
    if features[3].1 == 0.0 {
        issues.push(i18n::text(locale, "decision.prompt.issues.missingCriteria").to_string());
        suggestions.push(i18n::text(locale, "decision.prompt.suggestions.missingCriteria").to_string());
    }

    DecisionScore {
        score,
        max_score: 4,
        confidence,
        issues,
        suggestions,
        model_name: "Vokia Decision".to_string(),
        samples_learned,
    }
}

/// Avalia a qualidade estrutural de um plano com o modelo **Vokia Decision** (escala 0..=4).
#[cfg_attr(not(test), allow(dead_code))]
pub fn evaluate_plan(text: &str) -> DecisionScore {
    evaluate_plan_with_locale(text, Locale::PtBr)
}

/// Avalia a qualidade estrutural de um plano no idioma informado.
pub fn evaluate_plan_with_locale(text: &str, locale: Locale) -> DecisionScore {
    let lower = text.to_lowercase();
    let features = vec![
        (
            "len_adequate",
            if lower.contains("objetivo")
                || lower.contains("objective")
                || lower.contains("goal")
                || lower.contains("## ")
            {
                1.0
            } else {
                0.0
            },
        ),
        (
            "has_structure",
            if lower.contains("etapa")
                || lower.contains("lote")
                || lower.contains("passo")
                || lower.contains("step")
                || lower.contains("phase")
                || lower.contains("1.")
            {
                1.0
            } else {
                0.0
            },
        ),
        (
            "has_scope",
            if contains_any(&lower, SCOPE_HINTS) { 1.0 } else { 0.0 },
        ),
        (
            "has_criteria",
            if lower.contains("pronto")
                || lower.contains("verific")
                || lower.contains("teste")
                || lower.contains("critério")
                || lower.contains("criterio")
                || lower.contains("done")
                || lower.contains("test")
                || lower.contains("criteria")
            {
                1.0
            } else {
                0.0
            },
        ),
    ];

    let (ratio, confidence, samples_learned) = {
        let model = lock_decision();
        let (r, c) = model.predict(&features);
        (r, c, model.samples_learned)
    };
    let score = (ratio * 4.0).round().clamp(0.0, 4.0) as u8;

    let mut issues = Vec::new();
    let mut suggestions = Vec::new();
    if features[0].1 == 0.0 {
        issues.push(i18n::text(locale, "decision.plan.issues.missingGoal").to_string());
        suggestions.push(i18n::text(locale, "decision.plan.suggestions.missingGoal").to_string());
    }
    if features[1].1 == 0.0 {
        issues.push(i18n::text(locale, "decision.plan.issues.missingSteps").to_string());
        suggestions.push(i18n::text(locale, "decision.plan.suggestions.missingSteps").to_string());
    }
    if features[2].1 == 0.0 {
        issues.push(i18n::text(locale, "decision.plan.issues.missingFiles").to_string());
        suggestions.push(i18n::text(locale, "decision.plan.suggestions.missingFiles").to_string());
    }
    if features[3].1 == 0.0 {
        issues.push(i18n::text(locale, "decision.plan.issues.missingCriteria").to_string());
        suggestions.push(i18n::text(locale, "decision.plan.suggestions.missingCriteria").to_string());
    }

    DecisionScore {
        score,
        max_score: 4,
        confidence,
        issues,
        suggestions,
        model_name: "Vokia Decision".to_string(),
        samples_learned,
    }
}

/// Verifica se uma mensagem de delegação entre agentes tem contexto mínimo acionável.
#[cfg_attr(not(test), allow(dead_code))]
pub fn evaluate_delegation(text: &str) -> DecisionBool {
    evaluate_delegation_with_locale(text, Locale::PtBr)
}

/// Verifica se uma mensagem de delegação entre agentes tem contexto mínimo acionável no idioma informado.
#[cfg_attr(not(test), allow(dead_code))]
pub fn evaluate_delegation_with_locale(text: &str, locale: Locale) -> DecisionBool {
    let prompt_eval = evaluate_prompt_with_locale(text, locale);
    let value = prompt_eval.score >= 2 && text.trim().chars().count() >= 25;
    DecisionBool {
        value,
        confidence: prompt_eval.confidence,
        reasons: if value {
            vec![i18n::text(locale, "decision.delegation.ok").to_string()]
        } else {
            prompt_eval.issues
        },
    }
}

/// Registra o resultado real de um prompt/delegação para auto-melhora do **Vokia Decision**.
#[tauri::command]
pub fn record_decision_outcome(text: String, success: bool) -> u64 {
    let features = extract_prompt_features(&text);
    let target = if success { 1.0 } else { 0.0 };
    let mut model = lock_decision();
    model.update(&features, target);
    model.samples_learned
}

#[tauri::command]
pub fn evaluate_prompt_quality(app: AppHandle, text: String) -> DecisionScore {
    evaluate_prompt_with_locale(&text, locale_from_app(&app))
}

#[tauri::command]
pub fn evaluate_plan_quality(app: AppHandle, text: String) -> DecisionScore {
    evaluate_plan_with_locale(&text, locale_from_app(&app))
}

const MODEL_FILE_NAME: &str = "vokia-decision-model.json";

#[tauri::command]
pub fn save_decision_model(app: AppHandle) -> Result<String, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(MODEL_FILE_NAME);
    let snap = lock_decision().snapshot();
    let json = serde_json::to_string_pretty(&snap).map_err(|e| e.to_string())?;
    fs::write(&path, json).map_err(|e| e.to_string())?;
    Ok(path.display().to_string())
}

#[tauri::command]
pub fn export_decision_model() -> Result<String, String> {
    let snap = lock_decision().snapshot();
    serde_json::to_string_pretty(&snap).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn import_decision_model(json: String) -> Result<DecisionModelSnapshot, String> {
    let snap: DecisionModelSnapshot = serde_json::from_str(&json).map_err(|e| e.to_string())?;
    let mut model = lock_decision();
    model.apply_snapshot(snap);
    Ok(model.snapshot())
}

/// Calibra o **Vokia Decision** usando os fatos e arestas do grafo de memória do projeto.
#[tauri::command]
pub fn calibrate_decision_from_graph(
    app: AppHandle,
    project_id: i64,
) -> Result<DecisionModelSnapshot, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|e| e.to_string())?;
    let memories = db.list_project_memories(project_id).unwrap_or_default();
    let mut model = lock_decision();
    for mem in memories.iter().filter(|m| m.is_active()) {
        let features = extract_prompt_features(&mem.fact);
        model.update(&features, 1.0);
        model.graph_signals_used += 1;
    }
    Ok(model.snapshot())
}

const ROUTING_STOPWORDS: &[&str] = &[
    "para", "com", "sem", "que", "uma", "uns", "das", "dos", "nos", "nas", "por", "como", "isso",
    "aqui", "the", "and", "for", "with", "this", "that", "from", "into", "please", "favor",
];

fn tokenize_routing(text: &str) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut tokens = Vec::new();
    for raw in text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '-') {
        let tok = raw.trim().to_ascii_lowercase();
        if tok.len() < 3 || ROUTING_STOPWORDS.contains(&tok.as_str()) {
            continue;
        }
        if seen.insert(tok.clone()) {
            tokens.push(tok);
        }
    }
    tokens
}

pub fn route_message(text: &str, candidates: &[RoutingCandidate]) -> RoutingDecision {
    let model = lock_decision();
    let tokens = tokenize_routing(text);
    if candidates.is_empty() || tokens.is_empty() {
        return RoutingDecision {
            agent_id: None,
            confidence: 0.0,
            scores: Vec::new(),
            model_name: "Vokia Decision".to_string(),
            samples_learned: model.samples_learned,
        };
    }

    let mut scores: Vec<RoutingScore> = candidates
        .iter()
        .map(|candidate| {
            let role_tokens = tokenize_routing(&candidate.role);
            let instr_tokens = tokenize_routing(&candidate.instructions);
            let name_lower = candidate.name.to_ascii_lowercase();
            let learned = model.routing_weights.get(&candidate.id);
            let mut raw = 0.0_f32;
            for tok in &tokens {
                if tok == &name_lower {
                    raw += 1.5;
                }
                if role_tokens.iter().any(|r| r == tok || r.contains(tok) || tok.contains(r)) {
                    raw += 1.2;
                }
                if instr_tokens.iter().any(|i| i == tok) {
                    raw += 0.7;
                }
                if let Some(w) = learned.and_then(|map| map.get(tok)) {
                    raw += *w;
                }
            }
            RoutingScore {
                agent_id: candidate.id.clone(),
                score: raw,
            }
        })
        .collect();

    scores.sort_by(|a, b| b.score.total_cmp(&a.score));
    let top = scores.first().map_or(0.0, |s| s.score);
    let second = scores.get(1).map_or(0.0, |s| s.score);
    if top <= 0.0 {
        return RoutingDecision {
            agent_id: None,
            confidence: 0.0,
            scores,
            model_name: "Vokia Decision".to_string(),
            samples_learned: model.samples_learned,
        };
    }
    let margin = (top - second).max(0.0);
    let confidence = ((top / (top + 2.0)) * 0.55 + (margin / (top + 0.5)) * 0.45).clamp(0.0, 0.98);
    RoutingDecision {
        agent_id: scores.first().map(|s| s.agent_id.clone()),
        confidence,
        scores,
        model_name: "Vokia Decision".to_string(),
        samples_learned: model.samples_learned,
    }
}

pub fn record_routing_outcome(text: &str, agent_id: &str, positive: bool) -> u64 {
    let tokens = tokenize_routing(text);
    let delta = if positive { 0.35_f32 } else { -0.15_f32 };
    let mut model = lock_decision();
    if !tokens.is_empty() && !agent_id.trim().is_empty() {
        let entry = model.routing_weights.entry(agent_id.to_string()).or_default();
        for tok in tokens {
            let current = entry.get(&tok).copied().unwrap_or(0.0);
            entry.insert(tok, (current + delta).clamp(0.0, 4.0));
        }
        model.samples_learned += 1;
    }
    model.samples_learned
}

#[tauri::command]
pub fn route_message_decision(text: String, candidates: Vec<RoutingCandidate>) -> RoutingDecision {
    route_message(&text, &candidates)
}

#[tauri::command]
pub fn record_routing_decision(text: String, agent_id: String, positive: bool) -> u64 {
    record_routing_outcome(&text, &agent_id, positive)
}

#[cfg(test)]
mod tests;
