use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

use super::backlog::ensure_project;
use super::connection::Db;
use super::error::DbError;

const MODE_WORKTREE: &str = "worktree";
const MODE_LOCAL: &str = "local";
const LINEAR_TEAM_KEY_MAX_CHARS: usize = 10;
const SETTING_WORKSPACE_MODE: &str = "defaultWorkspaceMode";
const SETTING_BASE_REF: &str = "defaultBaseRef";
const SETTING_LINEAR_TEAM: &str = "linearTeamKey";

// Base dos cards do projeto: onde o agente trabalha e como as issues do GitHub e do Linear acompanham o card.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectCardSettings {
    // None deixa a política de worktree do mapa decidir.
    #[serde(default)]
    pub default_workspace_mode: Option<String>,
    #[serde(default)]
    pub default_base_ref: Option<String>,
    #[serde(default)]
    pub close_issues_on_done: bool,
    #[serde(default)]
    pub linear_team_key: Option<String>,
}

fn clean(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

impl ProjectCardSettings {
    fn validated(&self) -> Result<Self, DbError> {
        let invalid = |key: &str, value: &str| DbError::InvalidSetting(key.to_string(), value.to_string());
        let mode = clean(&self.default_workspace_mode);
        if let Some(mode) = mode.as_deref().filter(|mode| *mode != MODE_WORKTREE && *mode != MODE_LOCAL) {
            return Err(invalid(SETTING_WORKSPACE_MODE, mode));
        }
        let base_ref = clean(&self.default_base_ref);
        if let Some(base) = base_ref.as_deref().filter(|base| base.starts_with('-') || base.contains(char::is_whitespace)) {
            return Err(invalid(SETTING_BASE_REF, base));
        }
        let team = clean(&self.linear_team_key).map(|key| key.to_ascii_uppercase());
        let valid_team = |key: &str| key.len() <= LINEAR_TEAM_KEY_MAX_CHARS && key.chars().all(|c| c.is_ascii_alphanumeric());
        if let Some(team) = team.as_deref().filter(|team| !valid_team(team)) {
            return Err(invalid(SETTING_LINEAR_TEAM, team));
        }
        Ok(Self {
            default_workspace_mode: mode,
            default_base_ref: base_ref,
            close_issues_on_done: self.close_issues_on_done,
            linear_team_key: team,
        })
    }
}

impl Db {
    pub fn card_settings(&self, project_id: i64) -> Result<ProjectCardSettings, DbError> {
        let conn = self.read_conn()?;
        ensure_project(&conn, project_id)?;
        let stored = conn
            .query_row(
                "SELECT default_workspace_mode, default_base_ref, close_issues_on_done, linear_team_key \
                 FROM project_card_settings WHERE project_id = ?1",
                [project_id],
                |row| {
                    Ok(ProjectCardSettings {
                        default_workspace_mode: row.get(0)?,
                        default_base_ref: row.get(1)?,
                        close_issues_on_done: row.get(2)?,
                        linear_team_key: row.get(3)?,
                    })
                },
            )
            .optional()?;
        Ok(stored.unwrap_or_default())
    }

    pub fn save_card_settings(
        &self,
        project_id: i64,
        settings: &ProjectCardSettings,
    ) -> Result<ProjectCardSettings, DbError> {
        let settings = settings.validated()?;
        let conn = self.conn()?;
        ensure_project(&conn, project_id)?;
        conn.execute(
            "INSERT INTO project_card_settings \
                 (project_id, default_workspace_mode, default_base_ref, close_issues_on_done, linear_team_key) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT(project_id) DO UPDATE SET \
                 default_workspace_mode = excluded.default_workspace_mode, \
                 default_base_ref = excluded.default_base_ref, \
                 close_issues_on_done = excluded.close_issues_on_done, \
                 linear_team_key = excluded.linear_team_key",
            params![
                project_id,
                settings.default_workspace_mode,
                settings.default_base_ref,
                settings.close_issues_on_done,
                settings.linear_team_key,
            ],
        )?;
        Ok(settings)
    }
}
