// Agentes cujo modelo (o do perfil ou o econômico) saiu da lista do provedor.
use tauri::{AppHandle, Manager};

use crate::agents::{AgentProfile, AgentRegistry};
use crate::providers::ProviderRegistry;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvalidAgentModel {
    pub agent: String,
    pub agent_name: String,
    pub provider: String,
    pub model: String,
    pub available_models: Vec<String>,
}

fn invalid_model(
    agent: &AgentProfile,
    provider_id: &str,
    model: &str,
    providers: &ProviderRegistry,
) -> Option<InvalidAgentModel> {
    let model = model.trim();
    if model.is_empty() {
        return None;
    }
    let provider = providers.get(provider_id).ok()?;
    let listed = provider.models.is_empty() || provider.models.iter().any(|known| known.eq_ignore_ascii_case(model));
    (!listed).then(|| InvalidAgentModel {
        agent: agent.id.to_string(),
        agent_name: agent.name.clone(),
        provider: provider_id.to_string(),
        model: model.to_string(),
        available_models: provider.models,
    })
}

#[tauri::command]
pub fn validate_agent_models(app: AppHandle) -> Result<Vec<InvalidAgentModel>, String> {
    let providers = app.state::<ProviderRegistry>();
    let listing = app.state::<AgentRegistry>().listing(&providers).map_err(|error| error.to_string())?;
    let mut invalid = Vec::new();
    for agent in &listing.agents {
        invalid.extend(invalid_model(agent, &agent.cli, &agent.model, &providers));
        if !agent.follow_default_llm {
            if let Some(target) = &agent.economy_model {
                let model = target.model.as_deref().unwrap_or_default();
                invalid.extend(invalid_model(agent, &target.cli, model, &providers));
            }
        }
    }
    Ok(invalid)
}
