use super::excerpt::serialized_char_len;
use super::model::{HistoryReadMessage, HistoryReadResponse, HistoryWorkStepEntry};
use super::rows::RawMessageRow;
use super::super::work_steps::TurnWorkStepsRecord;

pub(super) fn infer_agent_from_message(row: &RawMessageRow) -> Option<&str> {
    if row.from_agent != "user" && !row.from_agent.trim().is_empty() {
        Some(row.from_agent.as_str())
    } else if row.to_agent != "user" && !row.to_agent.trim().is_empty() {
        Some(row.to_agent.as_str())
    } else {
        None
    }
}

pub(super) fn make_read_message(row: &RawMessageRow, text: String, total_chars: usize, next_offset: Option<usize>) -> HistoryReadMessage {
    HistoryReadMessage {
        message_id: row.id,
        timestamp: row.created_at,
        from: row.from_agent.clone(),
        to: row.to_agent.clone(),
        channel_id: row.channel_id,
        item_id: row.item_id.clone(),
        text,
        total_chars,
        truncated: next_offset.is_some(),
        next_offset,
    }
}

// Escolhe por busca binária o maior prefixo de `chars[start..]` que mantém o JSON serializado dentro de `max_total_chars`.
pub(super) fn fit_message_slice(
    row: &RawMessageRow,
    chars: &[char],
    start: usize,
    build_response: &impl Fn(HistoryReadMessage) -> HistoryReadResponse,
    max_total_chars: usize,
) -> (HistoryReadMessage, bool) {
    let total = chars.len();
    let clamped_start = start.min(total);
    let remaining_len = total.saturating_sub(clamped_start);

    // Tenta caber inteiro primeiro (caminho rápido).
    let full_slice: String = chars[clamped_start..].iter().collect();
    let full_msg = make_read_message(row, full_slice, total, None);
    if serialized_char_len(&build_response(full_msg.clone())) <= max_total_chars {
        return (full_msg, true);
    }

    if remaining_len == 0 {
        return (full_msg, false);
    }

    let mut lo = 0usize;
    let mut hi = remaining_len;
    while lo < hi {
        let mid = lo + (hi - lo).div_ceil(2);
        let end = clamped_start + mid;
        let next_offset = (end < total).then_some(end);
        let slice: String = chars[clamped_start..end].iter().collect();
        let candidate = make_read_message(row, slice, total, next_offset);
        if serialized_char_len(&build_response(candidate)) <= max_total_chars {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }

    let end = clamped_start + lo;
    let next_offset = (end < total).then_some(end);
    let slice: String = chars[clamped_start..end].iter().collect();
    let fitted = make_read_message(row, slice, total, next_offset);
    (fitted, lo > 0)
}

pub(super) fn pack_work_steps(
    response: &mut HistoryReadResponse,
    candidates: &[TurnWorkStepsRecord],
    db_has_more: bool,
    work_steps_offset: usize,
    budget_cap: usize,
) {
    if candidates.is_empty() {
        response.next_work_steps_offset = None;
        return;
    }
    let start_count = response.work_steps.len();
    let mut idx = start_count;
    while idx < candidates.len() {
        let entry = HistoryWorkStepEntry::from(candidates[idx].clone());
        let has_remaining_after = (idx + 1) < candidates.len() || db_has_more;
        response.work_steps.push(entry);
        response.next_work_steps_offset =
            has_remaining_after.then_some(work_steps_offset + response.work_steps.len());

        if serialized_char_len(response) <= budget_cap {
            idx += 1;
        } else {
            response.work_steps.pop();
            response.next_work_steps_offset = Some(work_steps_offset + response.work_steps.len());
            break;
        }
    }

    if response.work_steps.len() == candidates.len() && !db_has_more {
        response.next_work_steps_offset = None;
    } else if response.work_steps.len() < candidates.len() || db_has_more {
        response.next_work_steps_offset = Some(work_steps_offset + response.work_steps.len());
    }
}

pub(super) fn apply_pagination_fields(response: &mut HistoryReadResponse, has_more: bool) {
    response.has_more = has_more;
    if has_more {
        let oldest = response.messages.first().map(|msg| msg.message_id);
        response.next_before_message_id = oldest;
        response.next_cursor = oldest.map(|id| id.to_string());
    } else {
        response.next_before_message_id = None;
        response.next_cursor = None;
    }
}
