use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::agents::Agent;
use crate::db::{DbState, SETTING_ROUTING_TABLE};
use crate::orchestrator::routing::RoutingTable;
use crate::providers::ModelTier;
use crate::state::AppState;

use super::team::ensure_agent_exists;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetRoutingTableArgs {
    pub table: RoutingTable,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetStepModelArgs {
    pub project_id: i64,
    pub item_id: String,
    pub agent: Agent,
    // Ausente devolve a etapa ao roteamento automático.
    pub tier: Option<ModelTier>,
}

pub(crate) fn get_routing_table_exec(app: &AppHandle) -> Result<RoutingTable, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    Ok(RoutingTable::load(db))
}

pub(crate) fn set_routing_table_exec(
    app: &AppHandle,
    args: SetRoutingTableArgs,
) -> Result<RoutingTable, String> {
    let state = app.state::<DbState>();
    let db = state.require().map_err(|error| error.to_string())?;
    let raw = serde_json::to_string(&args.table).map_err(|error| error.to_string())?;
    db.save_setting(SETTING_ROUTING_TABLE, &raw)
        .map_err(|error| error.to_string())?;
    Ok(args.table)
}

// Vale para o próximo turno do agente neste card, até o usuário devolver a etapa ao automático.
pub(crate) fn set_step_model_exec(app: &AppHandle, args: SetStepModelArgs) -> Result<(), String> {
    ensure_agent_exists(&app.state::<crate::agents::AgentRegistry>(), &args.agent)?;
    app.state::<AppState>()
        .routing
        .set_user_choice(args.project_id, &args.item_id, &args.agent, args.tier);
    Ok(())
}

#[tauri::command]
pub fn get_routing_table(app: AppHandle) -> Result<RoutingTable, String> {
    get_routing_table_exec(&app)
}

#[tauri::command]
pub fn set_routing_table(app: AppHandle, table: RoutingTable) -> Result<RoutingTable, String> {
    set_routing_table_exec(&app, SetRoutingTableArgs { table })
}

#[tauri::command]
pub fn set_step_model(
    app: AppHandle,
    project_id: i64,
    item_id: String,
    agent: Agent,
    tier: Option<ModelTier>,
) -> Result<(), String> {
    set_step_model_exec(
        &app,
        SetStepModelArgs {
            project_id,
            item_id,
            agent,
            tier,
        },
    )
}
