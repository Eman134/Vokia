mod aggregate;
mod bucket;
mod model;
mod query;
mod range;
mod record;
mod reprice;
mod timezone;

pub use model::{UsageAnalyticsQuery, UsageAnalyticsResponse};
pub use range::UsageQueryError;
pub use record::{NewUsageRecord, UsageOutcome};
pub(super) use reprice::reprice_flawed_usage;
#[cfg(test)]
pub use record::diff_cumulative_usage;

pub const MAX_RANGE_DAYS: u32 = 367;
pub const DEFAULT_RANGE_DAYS: u32 = 30;
pub const VALID_ORIGINS: &[&str] = &["card", "quick", "triage", "review", "background"];

#[cfg(test)]
#[path = "../../../tests/usage_analytics_tests.rs"]
mod tests;

