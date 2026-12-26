use crate::session_key::SessionKey;
use crate::state::{DeferredSettlement, FlowQueue};

use super::super::error::RequestOutcome;
use super::batch::{upsert_deferred, worst_outcome};

// Tudo que um card parado deixa no estado do fluxo: sessões rodando, jobs, esperas, delegações, lotes e acertos.
pub(super) struct CardSweep<'a> {
    project_id: i64,
    item_id: &'a str,
    pub(super) active_keys: Vec<SessionKey>,
    pub(super) removed_db_ids: Vec<i64>,
    pub(super) settlements: Vec<DeferredSettlement>,
    pub(super) had_pending: bool,
}

impl<'a> CardSweep<'a> {
    pub(super) fn run(flow: &mut FlowQueue, project_id: i64, item_id: &'a str) -> Self {
        let mut sweep = Self {
            project_id,
            item_id,
            active_keys: Vec::new(),
            removed_db_ids: Vec::new(),
            settlements: Vec::new(),
            had_pending: false,
        };
        sweep.collect_running(flow);
        sweep.drop_pending_jobs(flow);
        sweep.drop_waiting(flow);
        sweep.drop_delegations(flow);
        sweep.drop_batches(flow);
        sweep.drop_card_state(flow);
        sweep
    }

    fn matches(&self, project_id: i64, item_id: Option<&str>) -> bool {
        project_id == self.project_id && item_id == Some(self.item_id)
    }

    fn fail(&mut self, run_id: Option<u64>) {
        if let Some(run_id) = run_id {
            upsert_deferred(&mut self.settlements, DeferredSettlement::failed(run_id, self.project_id));
        }
    }

    fn fail_deferred(&mut self, entries: Option<Vec<DeferredSettlement>>) {
        for mut entry in entries.into_iter().flatten() {
            entry.outcome = worst_outcome(entry.outcome, RequestOutcome::Failed);
            upsert_deferred(&mut self.settlements, entry);
        }
    }

    fn collect_running(&mut self, flow: &FlowQueue) {
        self.active_keys = flow
            .running
            .iter()
            .filter(|(key, running)| self.matches(key.project_id, Some(running.as_str())))
            .map(|(key, _)| key.clone())
            .collect();
    }

    fn drop_pending_jobs(&mut self, flow: &mut FlowQueue) {
        for (key, deque) in flow.pending.iter_mut() {
            if key.project_id != self.project_id {
                continue;
            }
            let (removed, kept) = std::mem::take(deque)
                .into_iter()
                .partition::<Vec<_>, _>(|job| job.context.item_id.as_deref() == Some(self.item_id));
            *deque = kept.into_iter().collect();
            self.had_pending |= !removed.is_empty();
            for job in removed {
                self.removed_db_ids.extend(job.db_id);
                self.fail(job.context.run_id);
            }
        }
    }

    fn drop_waiting(&mut self, flow: &mut FlowQueue) {
        let Some(waiting) = flow.waiting.get_mut(&self.project_id) else {
            return;
        };
        let (removed, kept) = std::mem::take(waiting)
            .into_iter()
            .partition::<Vec<_>, _>(|entry| entry.context.item_id.as_deref() == Some(self.item_id));
        *waiting = kept.into_iter().collect();
        self.had_pending |= !removed.is_empty();
        for entry in removed {
            self.fail(entry.context.run_id);
        }
    }

    fn drop_delegations(&mut self, flow: &mut FlowQueue) {
        let before = flow.active_delegations.len();
        flow.active_delegations
            .retain(|(project_id, _, item), _| !self.matches(*project_id, item.as_deref()));
        self.had_pending |= flow.active_delegations.len() != before;
    }

    fn drop_batches(&mut self, flow: &mut FlowQueue) {
        let card_batches: Vec<u64> = flow
            .batches
            .iter()
            .filter(|(_, batch)| self.matches(batch.project_id, batch.item_id.as_deref()))
            .map(|(id, _)| *id)
            .collect();
        for batch_id in card_batches {
            flow.batches.remove(&batch_id);
            self.had_pending = true;
            self.fail_deferred(flow.deferred_batch_settlements.remove(&batch_id));
        }
    }

    // O que esperava para acordar ou retomar o card parado não volta mais.
    fn drop_card_state(&mut self, flow: &mut FlowQueue) {
        flow.take_deferred_wakes(|pid, wake| self.matches(pid, wake.item_id.as_deref()));
        flow.held_requests
            .retain(|request| !self.matches(request.project_id, request.context.item_id.as_deref()));
        let card_key = (self.project_id, self.item_id.to_string());
        flow.open_branches.remove(&card_key);
        flow.ended.remove(&card_key);
        flow.stopped.remove(&card_key);
        flow.close_order(self.project_id, self.item_id);
        self.fail_deferred(flow.deferred_card_settlements.remove(&card_key));
    }
}
