

mod exchange;
mod turn_loop;
mod turn_reply;
mod turn_routing;
mod turn_delivery;
mod chain_end;
mod counters;
mod reporting;
mod decisions;
mod passages;
mod turn;
mod telemetry;
mod gates;
mod human_wait;

pub(super) use exchange::Exchange;
pub(super) use turn_loop::{run_turns, ExchangeOutcome};
pub(super) use decisions::{open_decision, open_decision_returning_id};
pub(super) use passages::{briefed_text_delegation, count_passage, edge_passages, record_passage};
pub(super) use turn::first_speaker;
pub(super) use telemetry::{record_turn_artifact_exchange, record_turn_usage, record_turn_work_steps, record_usage_with_outcome};
pub(crate) use gates::with_cache;

pub(super) const NO_CONVERSATION: usize = 0;
pub(super) const USER_LABEL: &str = "Usuário";

#[cfg(test)]
#[path = "../../../tests/backlog_cards_tests.rs"]
mod backlog_cards_tests;

#[cfg(test)]
#[path = "../../../tests/mcp_cut_tests.rs"]
mod mcp_cut_tests;

#[cfg(test)]
#[path = "../../../tests/turn_relay_tests.rs"]
mod turn_relay_tests;

