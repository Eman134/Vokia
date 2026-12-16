use std::time::{Duration, Instant};

use serde_json::{json, Value as Json};

use crate::claude::{ToolStatus, TurnActivity};

use super::super::transport::AcpTransport;
use super::session::AcpSessionHandle;
use super::session_setup::extract_session_id;

pub(super) const BACKGROUND_RECHECK_INTERVAL: Duration = Duration::from_secs(60);
pub(super) const MAX_BACKGROUND_WAIT: Duration = Duration::from_secs(3600);
pub(super) const CHILDREN_POLL_INTERVAL: Duration = Duration::from_secs(4);

pub(super) async fn collect_agent_children(
    handle: &AcpSessionHandle,
    transport: &AcpTransport,
    root_session_id: &str,
    include_sessions: bool,
) -> Vec<crate::events::AgentChildNode> {
    use crate::events::{AgentChildNode, AgentState};

    let mut nodes = Vec::new();
    if include_sessions && handle.flavor.checks_background_via_session_list() {
        if let Ok(list_res) = transport
            .request("session/list", json!({}), Duration::from_secs(3))
            .await
        {
            if let Some(sessions) = list_res.get("sessions").and_then(Json::as_array) {
                for sess in sessions {
                    let Some(sid) = extract_session_id(sess) else {
                        continue;
                    };
                    if sid == root_session_id {
                        continue;
                    }
                    let status = sess.get("status").and_then(Json::as_str).unwrap_or("");
                    let state = if status.eq_ignore_ascii_case("running") {
                        AgentState::Thinking
                    } else if status.eq_ignore_ascii_case("waiting") {
                        AgentState::Waiting
                    } else {
                        AgentState::Idle
                    };
                    let title = sess
                        .get("title")
                        .and_then(Json::as_str)
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or(&sid);
                    nodes.push(AgentChildNode {
                        id: format!("sess:{sid}"),
                        kind: "session".to_string(),
                        label: title.to_string(),
                        state,
                        pid: None,
                        parent_pid: None,
                    });
                }
            }
        }
    }

    let pid = transport.pid();
    let procs = tokio::task::spawn_blocking(move || crate::claude::list_descendant_processes(pid))
        .await
        .unwrap_or_default();
    for proc_info in procs {
        nodes.push(AgentChildNode {
            id: format!("proc:{}", proc_info.pid),
            kind: "process".to_string(),
            label: proc_info.name,
            state: AgentState::Thinking,
            pid: Some(proc_info.pid),
            parent_pid: Some(proc_info.parent_pid),
        });
    }
    nodes
}

pub(super) async fn should_extend_idle_deadline(
    handle: &AcpSessionHandle,
    transport: &AcpTransport,
    activity: &TurnActivity,
    prompt_started: Instant,
) -> bool {
    if !transport.is_alive() || prompt_started.elapsed() >= MAX_BACKGROUND_WAIT {
        return false;
    }
    if activity
        .tools
        .iter()
        .any(|t| t.status == ToolStatus::Running)
    {
        return true;
    }
    let pid = transport.pid();
    let has_child =
        tokio::task::spawn_blocking(move || crate::claude::has_active_child_process(pid))
            .await
            .unwrap_or(false);
    if has_child {
        return true;
    }
    if handle.flavor.checks_background_via_session_list() {
        if let Ok(list_res) = transport
            .request("session/list", json!({}), Duration::from_secs(5))
            .await
        {
            if let Some(sessions) = list_res.get("sessions").and_then(Json::as_array) {
                let any_running = sessions.iter().any(|sess| {
                    sess.get("status")
                        .and_then(Json::as_str)
                        .is_some_and(|s| s.eq_ignore_ascii_case("running"))
                });
                if any_running {
                    return true;
                }
            }
        }
    }
    false
}
