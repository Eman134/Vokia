use crate::agents::Agent;
use crate::claude::{TurnActivity, TurnUsage};
use crate::events::Speaker;
use crate::i18n::{self, locale_from_app};
use crate::mcp::Delegation;
use crate::orchestration::counters::TaskCounters;
use crate::orchestration::policy::{self, Passage, Verdict};
use crate::state::RequestContext;

use super::super::economy;
use super::super::emit::emit_message;
use super::super::error::FlowError;
use super::super::turns::{briefed_text_delegation, count_passage, edge_passages, open_decision, record_passage, Exchange};
use super::batch::{count_branch, with_batch};
use super::dispatch::{dispatch_notice, dispatch_request, max_instances_of};
use super::rules::limit_decision;

// Delegações pedidas por uma réplica: avisos seguem na hora; as demais passam pela mesma política e
// pelos mesmos contadores do lote do líder antes de virarem trocas paralelas do lote.
pub(super) struct ReplicaDelegations<'a, 'e> {
    pub(super) exchange: &'a Exchange<'e>,
    pub(super) agent: &'a Agent,
    pub(super) base: &'a Agent,
    pub(super) batch: Option<u64>,
    pub(super) notes: &'a mut Vec<String>,
    pub(super) activity: &'a mut Option<TurnActivity>,
    pub(super) usage: &'a mut Option<TurnUsage>,
}

impl ReplicaDelegations<'_, '_> {
    fn project_id(&self) -> i64 {
        self.exchange.key.project_id
    }

    // Sem delegação por ferramenta vale a linha `@Nome:` do texto; aviso (notify) não espera resposta no lote.
    pub(super) fn split_notices(
        &mut self,
        delegations: Vec<Delegation>,
        text_delegation: Option<(Agent, String)>,
    ) -> Result<Vec<(Agent, String)>, FlowError> {
        if delegations.is_empty() {
            return Ok(text_delegation
                .map(|delegation| briefed_text_delegation(self.exchange, delegation))
                .into_iter()
                .collect());
        }
        let mut requested = Vec::new();
        for delegation in delegations {
            if delegation.intent.notify {
                self.notify(&delegation)?;
            } else {
                requested.push((delegation.agent, delegation.request));
            }
        }
        Ok(requested)
    }

    fn notify(&self, delegation: &Delegation) -> Result<(), FlowError> {
        let exchange = self.exchange;
        let notice_item = delegation.intent.item_id.as_deref().or(exchange.item_id);
        let scope = crate::orchestrator::emit::MessageScope {
            channel_id: exchange.channel_id,
            item_id: notice_item,
        };
        emit_message(
            exchange.app,
            self.project_id(),
            Speaker::from(self.agent.clone()),
            Speaker::from(delegation.agent.clone()),
            &delegation.request,
            scope,
            None,
            None,
            self.usage.clone(),
        )?;
        dispatch_notice(
            exchange.app,
            exchange.state,
            exchange.orchestration,
            self.project_id(),
            self.agent,
            &delegation.agent,
            &delegation.request,
            exchange.run_id,
            notice_item,
            exchange.channel_id,
        )
    }

    // Devolve se alguma delegação saiu de fato.
    pub(super) fn dispatch(&mut self, requested: Vec<(Agent, String)>, limited: bool) -> Result<bool, FlowError> {
        let max_parallel = economy::max_parallel_of(self.exchange.state, self.exchange.orchestration);
        let mut dispatched_any = false;
        for (helper, request) in requested {
            let name = self.exchange.team.name_of(&helper).to_string();
            if limited {
                let locale = locale_from_app(self.exchange.app);
                self.notes.push(i18n::format(
                    locale,
                    "orchestrator.replicaDelegationMapLimit",
                    &[("agent", &name)],
                ));
                continue;
            }
            for (target, passage) in self.deliveries(&helper, &name)? {
                self.deliver(target, passage, &request, max_parallel)?;
                dispatched_any = true;
            }
        }
        Ok(dispatched_any)
    }

    // Mesma política e mesmos contadores do líder: sem isso, réplicas poderiam formar ciclo.
    fn verdict(&self, helper: &Agent) -> Verdict {
        let exchange = self.exchange;
        let check = |counters: &TaskCounters| {
            let passed = edge_passages(exchange.app, self.project_id(), exchange.item_id, counters);
            policy::check(exchange.orchestration, exchange.team, self.base, helper, counters, &passed, None)
        };
        self.batch
            .and_then(|id| with_batch(exchange.state, id, |open| check(&open.counters)))
            .unwrap_or_else(|| check(&TaskCounters::default()))
    }

    fn deliveries(&mut self, helper: &Agent, name: &str) -> Result<Vec<(Agent, Passage)>, FlowError> {
        let deliveries = match self.verdict(helper) {
            Verdict::Deliver(passage) => {
                let target = passage
                    .routed
                    .as_ref()
                    .map_or_else(|| helper.clone(), |routed| routed.to.clone());
                vec![(target, passage)]
            }
            Verdict::Fork(branches) => branches
                .into_iter()
                .filter_map(|branch| Some((branch.routed.as_ref()?.to.clone(), branch)))
                .collect(),
            Verdict::Refuse(motive) => {
                let locale = locale_from_app(self.exchange.app);
                self.notes.push(i18n::format(
                    locale,
                    "orchestrator.replicaDelegationRefused",
                    &[("agent", name), ("motive", &motive)],
                ));
                Vec::new()
            }
            Verdict::Escalate(motive) => {
                let exchange = self.exchange;
                open_decision(
                    exchange.app,
                    exchange.state,
                    self.agent,
                    self.project_id(),
                    exchange.item_id,
                    exchange.request,
                    limit_decision(motive),
                )?;
                Vec::new()
            }
        };
        Ok(deliveries)
    }

    fn deliver(&mut self, target: Agent, passage: Passage, request: &str, max_parallel: i64) -> Result<(), FlowError> {
        let exchange = self.exchange;
        let project_id = self.project_id();
        if let Some(id) = self.batch {
            with_batch(exchange.state, id, |open| {
                count_passage(&mut open.counters, self.base, &target, &passage);
            });
        }
        record_passage(
            exchange.app,
            exchange.run_id,
            project_id,
            exchange.item_id,
            exchange.channel_id,
            None,
            self.agent,
            &target,
            &passage,
            Some(request),
        )?;
        let mut context = RequestContext::new(exchange.run_id, exchange.item_id.map(str::to_string), exchange.channel_id);
        context.batch = self.batch;
        count_branch(exchange.state, project_id, exchange.item_id)?;
        dispatch_request(
            exchange.app,
            exchange.state,
            project_id,
            &target,
            request,
            context,
            max_instances_of(exchange.state, exchange.orchestration, &target),
            max_parallel,
        )?;
        emit_message(
            exchange.app,
            project_id,
            Speaker::from(self.agent.clone()),
            Speaker::from(target),
            request,
            exchange.scope(),
            self.activity.take(),
            None,
            self.usage.take(),
        )
    }
}
