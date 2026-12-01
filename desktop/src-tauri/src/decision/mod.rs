use serde::Serialize;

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
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionChoice {
    pub selected: String,
    pub confidence: f32,
    pub scores: Vec<(String, f32)>,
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
];

const CRITERIA_HINTS: &[&str] = &[
    "critério", "criterio", "pronto", "quando", "deve", "não fazer", "nao fazer",
    "evitar", "sem ", "apenas", "limite", "teste", "cargo", "npm", "validar", "garantir",
];

fn contains_any(lower: &str, patterns: &[&str]) -> bool {
    patterns.iter().any(|p| lower.contains(p))
}

/// Avalia a qualidade de um prompt durante a escrita (escala 0..=4).
pub fn evaluate_prompt(text: &str) -> DecisionScore {
    let trimmed = text.trim();
    let lower = trimmed.to_lowercase();
    let word_count = trimmed.split_whitespace().count();

    let mut score: u8 = 0;
    let mut issues = Vec::new();
    let mut suggestions = Vec::new();

    if word_count >= 5 && trimmed.chars().count() >= 20 {
        score += 1;
    } else {
        issues.push("Prompt muito curto ou genérico.".to_string());
        suggestions.push("Descreva o contexto mínimo do que precisa ser feito.".to_string());
    }

    if contains_any(&lower, ACTION_VERBS) {
        score += 1;
    } else {
        issues.push("Falta um verbo de ação claro.".to_string());
        suggestions.push("Comece com uma ação direta (ex: corrigir, implementar, otimizar).".to_string());
    }

    if contains_any(&lower, SCOPE_HINTS) || trimmed.contains('`') || trimmed.contains('/') {
        score += 1;
    } else {
        issues.push("Escopo ou arquivo-alvo não especificado.".to_string());
        suggestions.push("Cite o arquivo, tela, componente ou módulo afetado.".to_string());
    }

    if contains_any(&lower, CRITERIA_HINTS) {
        score += 1;
    } else {
        issues.push("Sem critério de aceite ou restrição.".to_string());
        suggestions.push("Indique como validar que ficou pronto ou o que evitar.".to_string());
    }

    let confidence = if word_count == 0 {
        1.0
    } else {
        (0.65 + (score as f32) * 0.08).min(0.97)
    };

    DecisionScore {
        score,
        max_score: 4,
        confidence,
        issues,
        suggestions,
    }
}

/// Avalia a qualidade estrutural de um plano antes da aprovação/execução (escala 0..=4).
pub fn evaluate_plan(text: &str) -> DecisionScore {
    let lower = text.to_lowercase();
    let mut score: u8 = 0;
    let mut issues = Vec::new();
    let mut suggestions = Vec::new();

    if lower.contains("objetivo") || lower.contains("## ") {
        score += 1;
    } else {
        issues.push("Plano sem seção de objetivo clara.".to_string());
        suggestions.push("Adicione um objetivo resumindo o problema e o resultado esperado.".to_string());
    }

    if lower.contains("etapa") || lower.contains("lote") || lower.contains("passo") || lower.contains("1.") {
        score += 1;
    } else {
        issues.push("Faltam etapas ou passos ordenados.".to_string());
        suggestions.push("Divida a execução em etapas claras.".to_string());
    }

    if contains_any(&lower, SCOPE_HINTS) {
        score += 1;
    } else {
        issues.push("Arquivos ou módulos-alvo não listados.".to_string());
        suggestions.push("Liste os arquivos que serão criados ou modificados.".to_string());
    }

    if lower.contains("pronto") || lower.contains("verific") || lower.contains("teste") || lower.contains("critério") || lower.contains("criterio") {
        score += 1;
    } else {
        issues.push("Sem critérios de verificação ou pronto.".to_string());
        suggestions.push("Inclua comandos de teste ou critérios objetivos de conclusão.".to_string());
    }

    DecisionScore {
        score,
        max_score: 4,
        confidence: 0.75 + (score as f32) * 0.05,
        issues,
        suggestions,
    }
}

/// Verifica se uma mensagem de delegação entre agentes tem contexto mínimo acionável.
pub fn evaluate_delegation(text: &str) -> DecisionBool {
    let prompt_eval = evaluate_prompt(text);
    let value = prompt_eval.score >= 2 && text.trim().chars().count() >= 25;
    DecisionBool {
        value,
        confidence: prompt_eval.confidence,
        reasons: if value {
            vec!["Delegação contém objetivo e contexto mínimo.".to_string()]
        } else {
            prompt_eval.issues
        },
    }
}

#[tauri::command]
pub fn evaluate_prompt_quality(text: String) -> DecisionScore {
    evaluate_prompt(&text)
}

#[tauri::command]
pub fn evaluate_plan_quality(text: String) -> DecisionScore {
    evaluate_plan(&text)
}

#[cfg(test)]
mod tests;
