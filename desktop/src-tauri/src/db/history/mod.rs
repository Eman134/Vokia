mod excerpt;
mod message_search;
mod model;
mod read;
mod read_pack;
mod read_work_steps;
mod rows;
mod search;

pub(super) use excerpt::fold_str;
pub use model::{
    CrossProjectRef, HistoryReadQuery, HistoryReadResponse, HistorySearchQuery, HistorySearchResponse,
    HistoryWorkStepEntry,
};

pub const HISTORY_SEARCH_DEFAULT_LIMIT: usize = 5;
pub const HISTORY_SEARCH_MAX_LIMIT: usize = 10;
pub const HISTORY_SEARCH_EXCERPT_MAX_CHARS: usize = 400;
pub const HISTORY_SEARCH_MAX_TOTAL_CHARS: usize = 8_000;

pub const HISTORY_READ_DEFAULT_LIMIT: usize = 10;
pub const HISTORY_READ_MAX_LIMIT: usize = 20;
pub const HISTORY_READ_MAX_TOTAL_CHARS: usize = 16_000;

pub const CONTEXT_RESET_MARKER: &str = "[context reset]";

