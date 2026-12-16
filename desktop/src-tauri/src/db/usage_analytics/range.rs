use chrono::{DateTime, Duration, FixedOffset, NaiveDate, TimeZone, Utc};

use crate::i18n::{self, Locale};

use super::super::error::DbError;
use super::model::UsageAnalyticsQuery;
use super::{DEFAULT_RANGE_DAYS, MAX_RANGE_DAYS};

const DATE_FORMAT: &str = "%Y-%m-%d";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UsageQueryError {
    InvalidTimezone(String),
    UnknownTimezone(String),
    InvalidDate(String),
    FromAfterTo,
    RangeTooLong(i64),
    DaysTooShort,
    DaysTooLong(u32),
    DateOutOfRange(String),
    DateInvalidInZone(String),
    InvalidOrigin(String),
}

impl UsageQueryError {
    pub fn localized(&self, locale: Locale) -> String {
        let max = MAX_RANGE_DAYS.to_string();
        let (key, vars): (&str, Vec<(&str, String)>) = match self {
            Self::InvalidTimezone(raw) => ("invalidTimezone", vec![("value", raw.clone())]),
            Self::UnknownTimezone(raw) => ("unknownTimezone", vec![("value", raw.clone())]),
            Self::InvalidDate(raw) => ("invalidDate", vec![("value", raw.clone())]),
            Self::FromAfterTo => ("fromAfterTo", vec![]),
            Self::RangeTooLong(days) => ("rangeTooLong", vec![("days", days.to_string()), ("max", max)]),
            Self::DaysTooShort => ("daysTooShort", vec![]),
            Self::DaysTooLong(days) => ("daysTooLong", vec![("days", days.to_string()), ("max", max)]),
            Self::DateOutOfRange(date) => ("dateOutOfRange", vec![("value", date.clone())]),
            Self::DateInvalidInZone(date) => ("dateInvalidInZone", vec![("value", date.clone())]),
            Self::InvalidOrigin(origin) => ("invalidOrigin", vec![("value", origin.clone())]),
        };
        let vars: Vec<(&str, &str)> = vars.iter().map(|(name, value)| (*name, value.as_str())).collect();
        i18n::format(locale, &format!("dbError.usageQuery.{key}"), &vars)
    }
}

impl From<UsageQueryError> for DbError {
    fn from(error: UsageQueryError) -> Self {
        DbError::InvalidUsageQuery(error)
    }
}

pub(super) fn format_date(date: NaiveDate) -> String {
    date.format(DATE_FORMAT).to_string()
}

pub(super) fn non_blank(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|s| !s.is_empty())
}

fn parse_bound_date(raw: &str, offset: FixedOffset) -> Result<NaiveDate, UsageQueryError> {
    let trimmed = raw.trim();
    if let Ok(date) = NaiveDate::parse_from_str(trimmed, DATE_FORMAT) {
        return Ok(date);
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(trimmed) {
        return Ok(dt.with_timezone(&offset).date_naive());
    }
    trimmed
        .parse::<i64>()
        .ok()
        .and_then(DateTime::<Utc>::from_timestamp_millis)
        .map(|dt| dt.with_timezone(&offset).date_naive())
        .ok_or_else(|| UsageQueryError::InvalidDate(trimmed.to_string()))
}

// Sem `from`, o período conta `days` para trás a partir de `to` (ou de hoje no fuso pedido).
pub(super) fn resolve_date_range(
    query: &UsageAnalyticsQuery,
    offset: FixedOffset,
    now_ms: i64,
) -> Result<(NaiveDate, NaiveDate, u32), UsageQueryError> {
    let now_utc = DateTime::<Utc>::from_timestamp_millis(now_ms).unwrap_or_else(Utc::now);
    let today = now_utc.with_timezone(&offset).date_naive();
    let days_back = |end: NaiveDate| -> Result<NaiveDate, UsageQueryError> {
        let days = validate_days(query.days.unwrap_or(DEFAULT_RANGE_DAYS))?;
        Ok(end - Duration::days(i64::from(days) - 1))
    };
    let (from_date, to_date) = match (non_blank(&query.from), non_blank(&query.to)) {
        (Some(from), Some(to)) => (parse_bound_date(from, offset)?, parse_bound_date(to, offset)?),
        (Some(from), None) => (parse_bound_date(from, offset)?, today),
        (None, Some(to)) => {
            let to = parse_bound_date(to, offset)?;
            (days_back(to)?, to)
        }
        (None, None) => (days_back(today)?, today),
    };
    if from_date > to_date {
        return Err(UsageQueryError::FromAfterTo);
    }
    let span = (to_date - from_date).num_days() + 1;
    if span > i64::from(MAX_RANGE_DAYS) {
        return Err(UsageQueryError::RangeTooLong(span));
    }
    Ok((from_date, to_date, span as u32))
}

fn validate_days(days: u32) -> Result<u32, UsageQueryError> {
    match days {
        0 => Err(UsageQueryError::DaysTooShort),
        days if days > MAX_RANGE_DAYS => Err(UsageQueryError::DaysTooLong(days)),
        days => Ok(days),
    }
}

pub(super) fn local_day_start_ms(date: NaiveDate, offset: FixedOffset) -> Result<i64, UsageQueryError> {
    let naive = date.and_hms_opt(0, 0, 0).ok_or_else(|| UsageQueryError::DateOutOfRange(date.to_string()))?;
    let local = offset
        .from_local_datetime(&naive)
        .single()
        .ok_or_else(|| UsageQueryError::DateInvalidInZone(date.to_string()))?;
    Ok(local.timestamp_millis())
}
