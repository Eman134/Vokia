use std::collections::{HashSet, VecDeque};

use crate::agents::Agent;
use crate::session_key::SessionKey;
use crate::state::{DeferredSettlement, FlowQueue};

use super::super::error::RequestOutcome;
use super::batch::{base_agent, upsert_deferred, worst_outcome};

// Busca em largura de quem espera, direta ou indiretamente, pelo agente parado; cada achado sai do estado do fluxo.
pub(super) struct WaiterSweep<'a> {
    project_id: i64,
    item_id: Option<&'a str>,
    visited: HashSet<Agent>,
    queue: VecDeque<Agent>,
    pub(super) waiters: Vec<(Agent, Option<String>)>,
    pub(super) settlements: Vec<DeferredSettlement>,
    pub(super) removed_db_ids: Vec<i64>,
}

impl<'a> WaiterSweep<'a> {
    pub(super) fn run(flow: &mut FlowQueue, project_id: i64, root: &Agent, item_id: Option<&'a str>) -> Self {
        let mut sweep = Self {
            project_id,
            item_id,
            visited: HashSet::from([root.clone()]),
            queue: VecDeque::from([root.clone()]),
            waiters: Vec::new(),
            settlements: Vec::new(),
            removed_db_ids: Vec::new(),
        };
        while let Some(current) = sweep.queue.pop_front() {
            sweep.step(flow, &current);
        }
        sweep
    }

    fn visit(&mut self, agent: Agent, item: Option<String>) {
        if self.visited.insert(agent.clone()) {
            self.queue.push_back(agent.clone());
            self.waiters.push((agent, item));
        }
    }

    fn same_item(&self, other: Option<&str>) -> bool {
        self.item_id.is_none_or(|id| other == Some(id))
    }

    fn fail(&mut self, run_id: Option<u64>) {
        if let Some(run_id) = run_id {
            upsert_deferred(&mut self.settlements, DeferredSettlement::failed(run_id, self.project_id));
        }
    }

    fn step(&mut self, flow: &mut FlowQueue, current: &Agent) {
        let key = SessionKey {
            project_id: self.project_id,
            agent: current.clone(),
        };
        let current_base = base_agent(current);
        self.wake_turn_waiters(flow, &key);
        let mut batches = HashSet::new();
        self.drop_reply_jobs(flow, &key, &mut batches);
        self.drop_waiting(flow, &current_base, &mut batches);
        self.drop_delegations(flow, current, &mut batches);
        self.drop_batches(flow, current, &current_base, &batches);
        self.wake_deferred(flow, current);
    }

    fn wake_turn_waiters(&mut self, flow: &mut FlowQueue, key: &SessionKey) {
        for waiter in flow.turn_waiters.remove(key).unwrap_or_default() {
            let waiter_key = SessionKey {
                project_id: self.project_id,
                agent: waiter.clone(),
            };
            let waiter_item = flow.running.get(&waiter_key).cloned();
            self.visit(waiter, waiter_item);
        }
    }

    fn drop_reply_jobs(&mut self, flow: &mut FlowQueue, key: &SessionKey, batches: &mut HashSet<u64>) {
        let Some(pending) = flow.pending.get_mut(key) else {
            return;
        };
        let (removed, kept) = std::mem::take(pending).into_iter().partition::<Vec<_>, _>(|job| {
            (job.context.reply_to.is_some() || job.context.batch.is_some())
                && self.same_item(job.context.item_id.as_deref())
        });
        *pending = kept.into_iter().collect();
        for job in removed {
            batches.extend(job.context.batch);
            if let Some(item) = job.context.item_id.as_deref() {
                decrement_open_branch(flow, self.project_id, item);
            }
            if let Some(requester) = job.context.reply_to {
                self.visit(requester, job.context.item_id);
            }
            self.fail(job.context.run_id);
            self.removed_db_ids.extend(job.db_id);
        }
    }

    fn drop_waiting(&mut self, flow: &mut FlowQueue, current_base: &Agent, batches: &mut HashSet<u64>) {
        let Some(waiting) = flow.waiting.get_mut(&self.project_id) else {
            return;
        };
        let (removed, kept) = std::mem::take(waiting).into_iter().partition::<Vec<_>, _>(|entry| {
            entry.base == *current_base && self.same_item(entry.context.item_id.as_deref())
        });
        *waiting = kept.into_iter().collect();
        for entry in removed {
            batches.extend(entry.context.batch);
            if let Some(item) = entry.context.item_id.as_deref() {
                decrement_open_branch(flow, self.project_id, item);
            }
            if let Some(requester) = entry.context.reply_to {
                self.visit(requester, entry.context.item_id);
            }
            self.fail(entry.context.run_id);
        }
    }

    fn drop_delegations(&self, flow: &mut FlowQueue, current: &Agent, batches: &mut HashSet<u64>) {
        flow.active_delegations.retain(|(project_id, to_agent, item), delegation| {
            let matches = *project_id == self.project_id && to_agent == current && self.same_item(item.as_deref());
            if matches {
                batches.extend(delegation.batch);
            }
            !matches
        });
    }

    fn drop_batches(&mut self, flow: &mut FlowQueue, current: &Agent, current_base: &Agent, matched: &HashSet<u64>) {
        let batches: Vec<(u64, Agent, Option<String>)> = flow
            .batches
            .iter()
            .filter(|(batch_id, batch)| {
                batch.project_id == self.project_id
                    && (matched.contains(batch_id)
                        || batch.started.contains(current)
                        || (batch.dispatched.contains(current_base) && self.same_item(batch.item_id.as_deref())))
            })
            .map(|(id, batch)| (*id, batch.leader.clone(), batch.item_id.clone()))
            .collect();
        for (batch_id, leader, batch_item) in batches {
            flow.batches.remove(&batch_id);
            for mut entry in flow.deferred_batch_settlements.remove(&batch_id).unwrap_or_default() {
                entry.outcome = worst_outcome(entry.outcome, RequestOutcome::Failed);
                upsert_deferred(&mut self.settlements, entry);
            }
            self.visit(leader, batch_item);
        }
    }

    fn wake_deferred(&mut self, flow: &mut FlowQueue, current: &Agent) {
        let project_id = self.project_id;
        for wake in flow.take_deferred_wakes(|pid, wake| pid == project_id && wake.from_agent == *current) {
            self.visit(wake.leader, wake.item_id);
        }
    }
}

fn decrement_open_branch(flow: &mut FlowQueue, project_id: i64, item_id: &str) {
    let key = (project_id, item_id.to_string());
    if let Some(count) = flow.open_branches.get_mut(&key) {
        *count = count.saturating_sub(1);
        if *count == 0 {
            flow.open_branches.remove(&key);
        }
    }
}
