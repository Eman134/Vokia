use serde::Deserialize;

use crate::providers::{
    ModelTier, ProviderConfig,
};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct OptionalProviderIdArgs {
    #[serde(default)]
    pub id: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetActiveLlmArgs {
    pub cli: String,
    #[serde(default, alias = "tier")]
    pub model_tier: Option<ModelTier>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SaveProviderArgs {
    pub config: ProviderConfig,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProviderIdArgs {
    pub id: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ProviderCommandsArgs {
    pub id: String,
    #[serde(default)]
    pub project_id: Option<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetProviderEnabledArgs {
    pub id: String,
    pub enabled: bool,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct InspectCliArgs {
    pub command: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct BuildSetupPromptArgs {
    pub cli_name: String,
    pub command: String,
    pub help_text: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct TestProviderConfigArgs {
    pub config: ProviderConfig,
    pub model: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct StartProviderLoginArgs {
    pub id: String,
    #[serde(default)]
    pub flow_id: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SubmitProviderLoginCodeArgs {
    pub id: String,
    pub code: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SetProviderEnvArgs {
    pub id: String,
    pub key: String,
    pub value: String,
    #[serde(default)]
    pub sensitive: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeleteProviderEnvArgs {
    pub id: String,
    pub key: String,
}
