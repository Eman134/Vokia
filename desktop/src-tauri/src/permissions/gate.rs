use std::collections::HashSet;
use std::sync::Mutex;

use tauri::{AppHandle, Emitter};

use crate::claude::{PermissionRequest, PermissionVerdict};
use crate::db::anchored_channel;
use crate::events::{Agent, VokiaEvent, EVENT_NAME};

use super::broker::PermissionBroker;
use super::mode::ExecutionMode;
use super::planning::{planning_outcome, PlanningOutcome, PLANNING_DENIAL};
use super::risk::{is_demanding, is_prototype_allowed};
use super::roots::{
    agent_extra_dirs, is_prototype_thread, project_root, prototype_always_roots, prototype_temp_roots,
    worktrees_root,
};
use super::rules::{approval_key, detail, root_grant_key, rule_allows, target_of};
use super::scope::ExecutionOrigin;

#[derive(Clone)]
pub struct PermissionGate<'a> {
    pub app: &'a AppHandle,
    pub broker: &'a PermissionBroker,
    pub agent: Agent,
    pub project_id: i64,
    pub item_id: Option<String>,
    // Thread avulsa de origem: o pedido aparece só nela.
    pub room_id: Option<String>,
    pub granted: &'a Mutex<HashSet<String>>,
    pub grant_per_session: bool,
}

impl PermissionGate<'_> {
    fn origin(&self) -> ExecutionOrigin {
        let item_id = self.item_id.as_deref();
        ExecutionOrigin {
            project_id: self.project_id,
            item_id: self.item_id.clone(),
            channel_id: self
                .room_id
                .is_none()
                .then(|| crate::orchestrator::agent_channel(self.app, self.project_id, &self.agent, item_id))
                .flatten(),
            room_id: self.room_id.clone(),
        }
    }

    pub async fn decide(self, request: PermissionRequest) -> PermissionVerdict {
        let origin = self.origin();
        let mode = self.broker.mode(self.app, &origin);
        if mode != ExecutionMode::Planning
            && rule_allows(self.app, self.project_id, &request.tool, &target_of(&request))
        {
            self.announce_by_rule(detail(&request), None);
            return PermissionVerdict::Allow;
        }
        let proj_root = project_root(self.app, self.project_id);
        let wt_root = worktrees_root(self.app, self.project_id);
        let always_proto_roots = prototype_always_roots(self.app, self.project_id, proj_root.as_deref());
        let mode_proto_roots = prototype_temp_roots();
        let in_prototype_mode = self.broker.is_prototype_mode(self.project_id)
            || is_prototype_thread(self.app, self.project_id, self.item_id.as_deref());
        let project_roots: Vec<String> = proj_root.iter().cloned().chain(wt_root.iter().cloned()).collect();
        if mode != ExecutionMode::Planning
            && is_prototype_allowed(
                &request.tool,
                &request.input,
                in_prototype_mode,
                &always_proto_roots,
                &mode_proto_roots,
                &project_roots,
            )
        {
            self.announce_by_rule(detail(&request), None);
            return PermissionVerdict::Allow;
        }
        let granted_roots: Vec<String> = always_proto_roots
            .into_iter()
            .chain(agent_extra_dirs(self.app, &self.agent))
            .collect();
        let demanding = is_demanding(
            &request.tool,
            &request.input,
            proj_root.as_deref(),
            wt_root.as_deref(),
            &granted_roots,
        );
        match mode {
            ExecutionMode::Bypass => return self.approve_by_mode(&request, mode),
            ExecutionMode::Planning => match planning_outcome(&request.tool, &request.input) {
                PlanningOutcome::Allow if !demanding => return self.approve_by_mode(&request, mode),
                PlanningOutcome::Allow | PlanningOutcome::Ask => {}
                PlanningOutcome::Deny => {
                    let locale = crate::i18n::locale_from_app(self.app);
                    return PermissionVerdict::Deny(Some(crate::i18n::text(locale, PLANNING_DENIAL).to_string()));
                }
            },
            ExecutionMode::Auto | ExecutionMode::Manual => {}
        }
        if mode == ExecutionMode::Auto && !demanding {
            return self.approve_by_mode(&request, mode);
        }
        let approval = approval_key(&request);
        let root_grant = root_grant_key(&request);
        if self.grant_per_session
            && (self.is_granted(&approval) || root_grant.as_deref().is_some_and(|key| self.is_granted(key)))
        {
            return PermissionVerdict::Allow;
        }
        let (verdict, root) = self
            .broker
            .request(self.app, self.agent.clone(), origin, request, demanding)
            .await;
        if verdict == PermissionVerdict::Allow && self.grant_per_session {
            match root_grant.filter(|_| root) {
                Some(key) => self.remember(key),
                None => self.remember(approval),
            }
        }
        verdict
    }

    // Aprovação automática: por regra salva (`mode` None) ou pelo modo de execução.
    fn announce_by_rule(&self, detail: String, mode: Option<ExecutionMode>) {
        // O aviso é uma linha da conversa de canal ou card; a thread avulsa tem a própria lista de atividade.
        if self.room_id.is_some() {
            return;
        }
        let item_id = self.item_id.as_deref();
        let channel_id = crate::orchestrator::agent_channel(self.app, self.project_id, &self.agent, item_id);
        let _ = self.app.emit(
            EVENT_NAME,
            VokiaEvent::PermissionByRule {
                agent: self.agent.clone(),
                detail,
                project_id: Some(self.project_id),
                bypass: mode == Some(ExecutionMode::Bypass),
                mode,
                channel_id: anchored_channel(channel_id, item_id),
                item_id: item_id.map(str::to_string),
            },
        );
    }

    fn approve_by_mode(&self, request: &PermissionRequest, mode: ExecutionMode) -> PermissionVerdict {
        self.announce_by_rule(detail(request), Some(mode));
        PermissionVerdict::Allow
    }

    // Lock envenenado vale como "não aprovado": o comando volta a ser perguntado.
    fn is_granted(&self, approval: &str) -> bool {
        self.granted
            .lock()
            .is_ok_and(|granted| granted.contains(approval))
    }

    fn remember(&self, approval: String) {
        if let Ok(mut granted) = self.granted.lock() {
            granted.insert(approval);
        }
    }
}
