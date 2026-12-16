use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use super::limits::NEXT_LEARNING_ID;

pub(super) struct ActiveReviewGuard<'a> {
    pub(super) flag: &'a AtomicBool,
}

impl<'a> Drop for ActiveReviewGuard<'a> {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}

pub(super) fn try_acquire_review_guard(flag: &AtomicBool) -> Option<ActiveReviewGuard<'_>> {
    flag.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .ok()
        .map(|_| ActiveReviewGuard { flag })
}

pub(super) fn now_millis_i64() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

pub(super) fn next_id(prefix: &str, now_ms: i64) -> String {
    let seq = NEXT_LEARNING_ID.fetch_add(1, Ordering::Relaxed);
    format!("{prefix}-{now_ms}-{seq}")
}
