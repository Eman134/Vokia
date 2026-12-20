use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

use crate::db::{DbState, SETTING_COMMAND_ALLOWLIST};
use crate::i18n::{self, locale_from_app, Locale};
use crate::permissions::{
    default_patterns, normalize_patterns, AllowlistError, CommandAllowlist,
};


const SHELL_TOOL: &str = "Bash";
const ROOT_RULE_SUFFIX: &str = " *";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CommandAllowlistView {
    pub patterns: Vec<String>,
    pub defaults: Vec<String>,
    pub customized: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetCommandAllowlistArgs {
    pub patterns: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct AddProjectCommandRuleArgs {
    pub project_id: i64,
    pub command: String,
}

fn error_text(locale: Locale, error: AllowlistError) -> String {
    let key = match error {
        AllowlistError::TooMany => "commands.allowlist.tooMany",
        AllowlistError::TooLong => "commands.allowlist.tooLong",
        AllowlistError::NoCommand => "commands.allowlist.noCommand",
        AllowlistError::ShellSyntax => "commands.allowlist.shellSyntax",
    };
    i18n::text(locale, key).to_string()
}

// Lista ilegível no banco não pode travar nem afrouxar o shell dos agentes: cai no padrão.
fn stored_patterns(app: &AppHandle) -> Option<Vec<String>> {
    let state = app.state::<DbState>();
    let settings = state.db()?.load_settings().ok()?;
    let raw = settings.get(SETTING_COMMAND_ALLOWLIST)?;
    let patterns: Vec<String> = serde_json::from_str(raw).ok()?;
    normalize_patterns(&patterns).ok()
}

pub(crate) fn load_command_allowlist(app: &AppHandle) -> CommandAllowlist {
    stored_patterns(app).map_or_else(CommandAllowlist::defaults, CommandAllowlist::from_patterns)
}

pub(crate) fn get_command_allowlist_exec(app: &AppHandle) -> Result<CommandAllowlistView, String> {
    let defaults = default_patterns();
    let stored = stored_patterns(app);
    Ok(CommandAllowlistView {
        customized: stored.as_ref().is_some_and(|patterns| *patterns != defaults),
        patterns: stored.unwrap_or_else(|| defaults.clone()),
        defaults,
    })
}

pub(crate) fn set_command_allowlist_exec(
    app: &AppHandle,
    args: SetCommandAllowlistArgs,
) -> Result<CommandAllowlistView, String> {
    let patterns =
        normalize_patterns(&args.patterns).map_err(|error| error_text(locale_from_app(app), error))?;
    let json = serde_json::to_string(&patterns).map_err(|error| error.to_string())?;
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.save_setting(SETTING_COMMAND_ALLOWLIST, &json)
        .map_err(|error| error.to_string())?;
    get_command_allowlist_exec(app)
}

pub(crate) fn reset_command_allowlist_exec(app: &AppHandle) -> Result<CommandAllowlistView, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    db.delete_setting(SETTING_COMMAND_ALLOWLIST)
        .map_err(|error| error.to_string())?;
    get_command_allowlist_exec(app)
}

// A regra do projeto vale para o comando exato ou para a raiz (`cargo *`), como as criadas por "Sempre neste projeto".
pub(crate) fn add_project_command_rule_exec(
    app: &AppHandle,
    args: AddProjectCommandRuleArgs,
) -> Result<(), String> {
    let locale = locale_from_app(app);
    let rule = normalize_patterns(&[args.command])
        .map_err(|error| error_text(locale, error))?
        .pop()
        .ok_or_else(|| error_text(locale, AllowlistError::NoCommand))?;
    let root_only = rule
        .strip_suffix(ROOT_RULE_SUFFIX)
        .is_none_or(|root| !root.contains(' '));
    if !root_only {
        return Err(i18n::text(locale, "commands.allowlist.projectRoot").to_string());
    }
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64);
    db.save_permission_rule(args.project_id, SHELL_TOOL, &rule, now)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_command_allowlist(app: AppHandle) -> Result<CommandAllowlistView, String> {
    get_command_allowlist_exec(&app)
}

#[tauri::command]
pub fn set_command_allowlist(app: AppHandle, patterns: Vec<String>) -> Result<CommandAllowlistView, String> {
    set_command_allowlist_exec(&app, SetCommandAllowlistArgs { patterns })
}

#[tauri::command]
pub fn reset_command_allowlist(app: AppHandle) -> Result<CommandAllowlistView, String> {
    reset_command_allowlist_exec(&app)
}

#[tauri::command]
pub fn add_project_command_rule(app: AppHandle, project_id: i64, command: String) -> Result<(), String> {
    add_project_command_rule_exec(&app, AddProjectCommandRuleArgs { project_id, command })
}

