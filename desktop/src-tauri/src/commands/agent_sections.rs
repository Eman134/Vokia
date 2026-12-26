use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

use crate::agents::{Agent, AgentRegistry};
use crate::db::{DbState, SETTING_AGENT_SECTIONS};

const EVENT_AGENT_SECTIONS_CHANGED: &str = "agent-sections-changed";
const SECTION_NAME_MAX_CHARS: usize = 40;
const VOKIA_SECTION_ID: &str = "time-padrao";
const VOKIA_SECTION_NAME: &str = "Vokia";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentSection {
    pub id: String,
    pub name: String,
    pub collapsed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentSectionsState {
    pub sections: Vec<AgentSection>,
    pub assignments: HashMap<String, String>,
    pub uncategorized_collapsed: bool,
    pub default_seeded: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AssignAgentSectionArgs {
    pub agent: String,
    pub section: Option<String>,
    #[serde(default = "default_create_if_missing")]
    pub create_if_missing: bool,
}

fn default_create_if_missing() -> bool {
    true
}

fn normalize_section_name(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(SECTION_NAME_MAX_CHARS)
        .collect()
}

fn make_section_id(name: &str, existing: &HashSet<String>) -> String {
    let mut slug = String::new();
    let mut last_dash = true;
    for ch in name.chars() {
        let lower = ch.to_ascii_lowercase();
        if lower.is_ascii_alphanumeric() {
            slug.push(lower);
            last_dash = false;
        } else if !last_dash {
            slug.push('-');
            last_dash = true;
        }
    }
    let slug = slug.trim_matches('-');
    let base = if slug.is_empty() { "secao" } else { slug };
    if !existing.contains(base) {
        return base.to_string();
    }
    let mut index = 2usize;
    loop {
        let candidate = format!("{base}-{index}");
        if !existing.contains(&candidate) {
            return candidate;
        }
        index += 1;
    }
}

fn pinned_agents() -> [Agent; 2] {
    [Agent::ember(), Agent::advisor()]
}

fn pin_vokia_section(state: &mut AgentSectionsState) {
    match state.sections.iter_mut().find(|s| s.id == VOKIA_SECTION_ID) {
        Some(section) => section.name = VOKIA_SECTION_NAME.to_string(),
        None => state.sections.insert(
            0,
            AgentSection {
                id: VOKIA_SECTION_ID.to_string(),
                name: VOKIA_SECTION_NAME.to_string(),
                collapsed: false,
            },
        ),
    }
    for agent in pinned_agents() {
        state
            .assignments
            .insert(agent.to_string(), VOKIA_SECTION_ID.to_string());
    }
}

fn sanitize_state(mut state: AgentSectionsState) -> AgentSectionsState {
    let mut valid_ids = HashSet::new();
    let mut cleaned_sections = Vec::with_capacity(state.sections.len());
    for section in state.sections.drain(..) {
        let id = section.id.trim().to_string();
        let name = normalize_section_name(&section.name);
        if id.is_empty() || name.is_empty() || !valid_ids.insert(id.clone()) {
            continue;
        }
        cleaned_sections.push(AgentSection {
            id,
            name,
            collapsed: section.collapsed,
        });
    }
    state.sections = cleaned_sections;
    state
        .assignments
        .retain(|_, section_id| valid_ids.contains(section_id));
    pin_vokia_section(&mut state);
    state
}

pub(crate) fn get_agent_sections_exec(app: &AppHandle) -> Result<AgentSectionsState, String> {
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    let settings = db.load_settings().map_err(|e| e.to_string())?;
    let parsed: AgentSectionsState = settings
        .get(SETTING_AGENT_SECTIONS)
        .and_then(|raw| serde_json::from_str(raw).ok())
        .unwrap_or_default();
    Ok(sanitize_state(parsed))
}

pub(crate) fn save_agent_sections_exec(
    app: &AppHandle,
    state: AgentSectionsState,
) -> Result<AgentSectionsState, String> {
    let mut clean = sanitize_state(state);
    clean.default_seeded = true;
    let json = serde_json::to_string(&clean).map_err(|e| e.to_string())?;
    let db_state = app.state::<DbState>();
    let db = db_state.require().map_err(|e| e.to_string())?;
    db.save_setting(SETTING_AGENT_SECTIONS, &json)
        .map_err(|e| e.to_string())?;
    let _ = app.emit(EVENT_AGENT_SECTIONS_CHANGED, &clean);
    Ok(clean)
}

pub(crate) fn assign_agent_section_exec(
    app: &AppHandle,
    args: AssignAgentSectionArgs,
) -> Result<AgentSectionsState, String> {
    let team = app
        .state::<AgentRegistry>()
        .team()
        .map_err(|e| e.to_string())?;
    let agent = team.named(&args.agent).ok_or_else(|| {
        crate::i18n::format(
            crate::i18n::locale_from_app(app),
            "agents.notFound",
            &[("name", &args.agent)],
        )
    })?;
    let mut state = get_agent_sections_exec(app)?;
    let target = args
        .section
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let stays_pinned = target
        .is_some_and(|raw| raw == VOKIA_SECTION_ID || raw.eq_ignore_ascii_case(VOKIA_SECTION_NAME));
    if pinned_agents().contains(&agent) && !stays_pinned {
        return Err(crate::i18n::format(
            crate::i18n::locale_from_app(app),
            "agents.sectionLocked",
            &[("name", &args.agent), ("section", VOKIA_SECTION_NAME)],
        ));
    }
    match target {
        None => {
            state.assignments.remove(agent.as_str());
        }
        Some(raw) => {
            let existing_id = state
                .sections
                .iter()
                .find(|s| s.id == raw || s.name.eq_ignore_ascii_case(raw))
                .map(|s| s.id.clone());
            let section_id = match existing_id {
                Some(id) => id,
                None if args.create_if_missing => {
                    let name = normalize_section_name(raw);
                    if name.is_empty() {
                        return Err("Section name cannot be empty".to_string());
                    }
                    let existing: HashSet<String> =
                        state.sections.iter().map(|s| s.id.clone()).collect();
                    let id = make_section_id(&name, &existing);
                    state.sections.push(AgentSection {
                        id: id.clone(),
                        name,
                        collapsed: false,
                    });
                    id
                }
                None => return Err(format!("Agent section not found: {raw}")),
            };
            state.assignments.insert(agent.to_string(), section_id);
        }
    }
    save_agent_sections_exec(app, state)
}

#[tauri::command]
pub fn get_agent_sections(app: AppHandle) -> Result<AgentSectionsState, String> {
    get_agent_sections_exec(&app)
}

#[tauri::command]
pub fn save_agent_sections(
    app: AppHandle,
    state: AgentSectionsState,
) -> Result<AgentSectionsState, String> {
    save_agent_sections_exec(&app, state)
}

#[tauri::command]
pub fn assign_agent_section(
    app: AppHandle,
    agent: String,
    section: Option<String>,
    create_if_missing: Option<bool>,
) -> Result<AgentSectionsState, String> {
    assign_agent_section_exec(
        &app,
        AssignAgentSectionArgs {
            agent,
            section,
            create_if_missing: create_if_missing.unwrap_or(true),
        },
    )
}
