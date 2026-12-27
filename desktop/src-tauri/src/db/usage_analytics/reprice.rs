use std::collections::HashMap;

use rusqlite::{params, Connection};
use serde_json::{json, Value as Json};

use super::super::usage_pricing::{PriceQuery, TokenCounts, CLAUDE_CLI_PROVIDER};

// Essa tabela cobrava versões novas do Claude pelo preço genérico da família e contava tokens do Codex em dobro.
const FLAWED_BASIS: &str = "api-table@2026-04-01:%";
const CODEX_PROVIDER: &str = "codex";
const MESSAGE_TABLES: [&str; 2] = ["messages", "ephemeral_messages"];
const COST_TOLERANCE_USD: f64 = 1e-6;

type UsageKey = (String, String, [u64; 5]);

struct FlawedRow {
    id: i64,
    provider: String,
    model: String,
    tokens: TokenCounts,
}

struct Repriced {
    tokens: TokenCounts,
    cost_usd: Option<f64>,
    price_basis: Option<String>,
}

fn key_of(provider: &str, model: &str, tokens: TokenCounts) -> UsageKey {
    let counts = [
        tokens.input_tokens,
        tokens.cached_input_tokens,
        tokens.cache_write_tokens,
        tokens.output_tokens,
        tokens.thought_tokens,
    ];
    (provider.to_string(), model.to_string(), counts)
}

impl FlawedRow {
    fn exclusive_tokens(&self) -> TokenCounts {
        let mut tokens = self.tokens;
        if self.provider == CODEX_PROVIDER {
            tokens.input_tokens = tokens.input_tokens.saturating_sub(tokens.cached_input_tokens);
            tokens.output_tokens = tokens.output_tokens.saturating_sub(tokens.thought_tokens);
        }
        tokens
    }

    fn reprice(&self) -> Repriced {
        let tokens = self.exclusive_tokens();
        let estimate =
            PriceQuery { provider: &self.provider, model: &self.model, tokens, request_prompt_tokens: None }.estimate();
        Repriced {
            tokens,
            cost_usd: estimate.as_ref().map(|estimate| estimate.cost_usd),
            price_basis: estimate.map(|estimate| estimate.price_basis),
        }
    }
}

fn flawed_rows(conn: &Connection) -> rusqlite::Result<Vec<FlawedRow>> {
    let mut statement = conn.prepare(
        "SELECT id, provider_id, model, input_tokens, cached_input_tokens, cache_write_tokens,
                output_tokens, thought_tokens
         FROM usage_records WHERE price_basis LIKE ?1",
    )?;
    let rows = statement.query_map([FLAWED_BASIS], |row| {
        let count = |index| row.get::<_, i64>(index).map(|value| value.max(0) as u64);
        Ok(FlawedRow {
            id: row.get(0)?,
            provider: row.get(1)?,
            model: row.get(2)?,
            tokens: TokenCounts {
                input_tokens: count(3)?,
                cached_input_tokens: count(4)?,
                cache_write_tokens: count(5)?,
                output_tokens: count(6)?,
                thought_tokens: count(7)?,
            },
        })
    })?;
    rows.collect()
}

fn message_key(usage: &Json) -> Option<UsageKey> {
    let count = |field: &str| usage.get(field).and_then(Json::as_u64).unwrap_or(0);
    let tokens = TokenCounts {
        input_tokens: count("inputTokens"),
        cached_input_tokens: count("cachedInputTokens"),
        cache_write_tokens: count("cacheWriteTokens"),
        output_tokens: count("outputTokens"),
        thought_tokens: count("thoughtTokens"),
    };
    Some(key_of(usage.get("provider")?.as_str()?, usage.get("model")?.as_str()?, tokens))
}

// A CLI do Claude informa o custo acumulado da sessão, e a mensagem guardava esse acumulado como se fosse do turno.
fn is_session_running_total(reported: f64, turn_cost: f64, earlier: &[f64]) -> bool {
    earlier.iter().any(|previous| (reported - turn_cost - previous).abs() < COST_TOLERANCE_USD)
}

fn corrected_message(usage: &mut Json, repriced: &Repriced, earlier: &[f64]) -> bool {
    let reported = usage.get("costUsd").and_then(Json::as_f64);
    let is_claude = usage.get("provider").and_then(Json::as_str) == Some(CLAUDE_CLI_PROVIDER);
    if let (true, Some(reported)) = (is_claude, reported) {
        if !repriced.cost_usd.is_some_and(|cost| is_session_running_total(reported, cost, earlier)) {
            return false;
        }
    }
    let Some(fields) = usage.as_object_mut() else {
        return false;
    };
    for (field, value) in
        [("inputTokens", repriced.tokens.input_tokens), ("outputTokens", repriced.tokens.output_tokens)]
    {
        if fields.contains_key(field) {
            fields.insert(field.to_string(), json!(value));
        }
    }
    match repriced.cost_usd {
        Some(cost) => fields.insert("costUsd".to_string(), json!(cost)),
        None => fields.remove("costUsd"),
    };
    true
}

fn correct_messages(conn: &Connection, table: &str, repriced: &HashMap<UsageKey, Repriced>) -> rusqlite::Result<()> {
    let messages: Vec<(i64, String, String)> = conn
        .prepare(&format!("SELECT id, from_agent, usage FROM {table} WHERE usage IS NOT NULL ORDER BY id"))?
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut reported_by_agent: HashMap<String, Vec<f64>> = HashMap::new();
    for (id, agent, raw) in messages {
        let Ok(mut usage) = serde_json::from_str::<Json>(&raw) else {
            continue;
        };
        let earlier = reported_by_agent.entry(agent).or_default();
        let reported = usage.get("costUsd").and_then(Json::as_f64);
        let matched = message_key(&usage).and_then(|key| repriced.get(&key));
        if matched.is_some_and(|repriced| corrected_message(&mut usage, repriced, earlier)) {
            conn.execute(&format!("UPDATE {table} SET usage = ?1 WHERE id = ?2"), params![usage.to_string(), id])?;
        }
        earlier.extend(reported);
    }
    Ok(())
}

// Roda a cada abertura do banco, mas só há trabalho enquanto existir linha com a tabela antiga.
pub(in crate::db) fn reprice_flawed_usage(conn: &mut Connection) -> rusqlite::Result<()> {
    let rows = flawed_rows(conn)?;
    if rows.is_empty() {
        return Ok(());
    }
    let transaction = conn.transaction()?;
    let mut by_usage = HashMap::new();
    for row in &rows {
        let repriced = row.reprice();
        transaction.execute(
            "UPDATE usage_records
             SET input_tokens = ?1, output_tokens = ?2, cost_usd_estimated = ?3, price_basis = ?4
             WHERE id = ?5",
            params![
                repriced.tokens.input_tokens as i64,
                repriced.tokens.output_tokens as i64,
                repriced.cost_usd,
                repriced.price_basis,
                row.id
            ],
        )?;
        by_usage.insert(key_of(&row.provider, &row.model, row.tokens), repriced);
    }
    for table in MESSAGE_TABLES {
        correct_messages(&transaction, table, &by_usage)?;
    }
    transaction.commit()
}
