use chrono::{DateTime, Duration, FixedOffset, NaiveDate, Utc};
use rusqlite::{params_from_iter, types::Value as SqlValue};

use super::super::connection::Db;
use super::super::error::DbError;
use super::super::usage_pricing::PRICING_VERSION;
use super::aggregate::UsageAggregation;
use super::bucket::StoredUsageRow;
use super::model::{UsageAnalyticsQuery, UsageAnalyticsResponse, UsageRange};
use super::range::{format_date, local_day_start_ms, non_blank, resolve_date_range};
use super::timezone::{format_offset, resolve_timezone};

const BASE_SELECT: &str = "SELECT u.occurred_at, u.project_id, u.card_id, b.title, b.public_id, b.effort,
        u.agent_id, u.provider_id, u.model,
        u.input_tokens, u.cached_input_tokens, u.cache_write_tokens, u.output_tokens, u.thought_tokens,
        u.cost_usd_estimated, u.price_basis, u.is_fallback, u.duration_ms
 FROM usage_records u
 LEFT JOIN backlog_items b ON b.id = u.card_id AND (u.project_id IS NULL OR b.project_id = u.project_id)
 WHERE u.occurred_at >= ?1 AND u.occurred_at < ?2";
const ORDER_BY: &str = " ORDER BY u.occurred_at ASC, u.id ASC";

// Monta o SQL com parâmetros posicionais: cada filtro opcional acrescenta o próprio `?N`.
struct UsageFilter {
    sql: String,
    params: Vec<SqlValue>,
}

impl UsageFilter {
    fn new(start_ms: i64, end_exclusive_ms: i64) -> Self {
        Self {
            sql: BASE_SELECT.to_string(),
            params: vec![SqlValue::Integer(start_ms), SqlValue::Integer(end_exclusive_ms)],
        }
    }

    fn bind(&mut self, value: SqlValue) -> usize {
        self.params.push(value);
        self.params.len()
    }

    fn apply(mut self, query: &UsageAnalyticsQuery) -> Self {
        if let Some(project_id) = query.project_id {
            let idx = self.bind(SqlValue::Integer(project_id));
            self.sql.push_str(&format!(" AND u.project_id = ?{idx}"));
        }
        // Filtrar um agente inclui as réplicas dele (`agente-2`, `agente-3`...).
        if let Some(agent_id) = non_blank(&query.agent_id) {
            let base = crate::agents::replica_of(agent_id).map_or(agent_id, |(base, _)| base);
            let exact = self.bind(SqlValue::Text(base.to_string()));
            let replicas = self.bind(SqlValue::Text(format!("{base}-[0-9]*")));
            self.sql.push_str(&format!(" AND (u.agent_id = ?{exact} OR u.agent_id GLOB ?{replicas})"));
        }
        if let Some(provider_id) = non_blank(&query.provider_id) {
            let idx = self.bind(SqlValue::Text(provider_id.to_string()));
            self.sql.push_str(&format!(" AND u.provider_id = ?{idx}"));
        }
        self.sql.push_str(ORDER_BY);
        self
    }
}

impl Db {
    pub fn query_usage_analytics(&self, query: &UsageAnalyticsQuery) -> Result<UsageAnalyticsResponse, DbError> {
        self.query_usage_analytics_at(Utc::now().timestamp_millis(), query)
    }

    pub fn query_usage_analytics_at(
        &self,
        now_ms: i64,
        query: &UsageAnalyticsQuery,
    ) -> Result<UsageAnalyticsResponse, DbError> {
        let (offset, timezone) = resolve_timezone(query.timezone.as_deref())?;
        let (from_date, to_date, days) = resolve_date_range(query, offset, now_ms)?;
        let start_ms = local_day_start_ms(from_date, offset)?;
        let end_exclusive_ms = local_day_start_ms(to_date + Duration::days(1), offset)?;
        let rows = self.load_usage_rows(UsageFilter::new(start_ms, end_exclusive_ms).apply(query))?;

        let mut aggregation = UsageAggregation::default();
        for row in &rows {
            aggregation.add(row, local_day(row.occurred_at, offset, from_date));
        }
        let usage = aggregation.finish();
        Ok(UsageAnalyticsResponse {
            range: UsageRange {
                from: format_date(from_date),
                to: format_date(to_date),
                days,
                timezone,
                offset: format_offset(offset),
            },
            totals: usage.totals,
            savings: usage.savings,
            daily_by_provider: usage.daily_by_provider,
            daily: usage.daily,
            by_provider: usage.by_provider,
            by_agent: usage.by_agent,
            by_model: usage.by_model,
            by_task: usage.by_task,
            pricing_version: PRICING_VERSION.to_string(),
            cost_disclaimer: crate::i18n::text(crate::i18n::locale_from_db(self), "usageAnalytics.costDisclaimer")
                .to_string(),
        })
    }

    fn load_usage_rows(&self, filter: UsageFilter) -> Result<Vec<StoredUsageRow>, DbError> {
        let conn = self.read_conn()?;
        let mut statement = conn.prepare_cached(&filter.sql)?;
        let rows = statement.query_map(params_from_iter(filter.params), StoredUsageRow::from_row)?;
        Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
    }
}

fn local_day(occurred_at: i64, offset: FixedOffset, fallback: NaiveDate) -> String {
    let date = DateTime::<Utc>::from_timestamp_millis(occurred_at)
        .map(|dt| dt.with_timezone(&offset).date_naive())
        .unwrap_or(fallback);
    format_date(date)
}
