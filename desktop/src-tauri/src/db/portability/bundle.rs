use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;

use crate::db::error::DbError;

use super::error::BundleError;
use super::model::{PortableAgent, PortableFlow, PortableRole};

pub const SCHEMA_ROLE_V1: &str = "vokia/role@1";
pub const SCHEMA_AGENT_V1: &str = "vokia/agent@1";
pub const SCHEMA_FLOW_V1: &str = "vokia/flow@1";
const SCHEMA_LEGACY_AGENT: &str = "legacy/agent";

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct BundleEnvelope<'a, T> {
    schema: &'a str,
    exported_at: String,
    app_version: &'a str,
    payload: &'a T,
}

pub(super) enum BundleContent {
    Role(PortableRole),
    Agent(PortableAgent),
    Flow(PortableFlow),
}

pub(super) struct Bundle {
    pub(super) schema: &'static str,
    pub(super) content: BundleContent,
}

impl Bundle {
    pub(super) fn role(role: PortableRole) -> Self {
        Self { schema: SCHEMA_ROLE_V1, content: BundleContent::Role(role) }
    }

    pub(super) fn agent(agent: PortableAgent) -> Self {
        Self { schema: SCHEMA_AGENT_V1, content: BundleContent::Agent(agent) }
    }

    pub(super) fn flow(flow: PortableFlow) -> Self {
        Self { schema: SCHEMA_FLOW_V1, content: BundleContent::Flow(flow) }
    }

    pub(super) fn parse(raw: &str) -> Result<Self, BundleError> {
        let mut value: Value = serde_json::from_str(raw).map_err(|e| BundleError::InvalidJson(e.to_string()))?;
        let Some(schema) = value.get("schema").and_then(Value::as_str).map(str::to_string) else {
            // Export antigo de agente, sem o campo schema.
            let agent = payload(value, BundleError::Unrecognized)?;
            return Ok(Self { schema: SCHEMA_LEGACY_AGENT, content: BundleContent::Agent(agent) });
        };
        let content = value.get_mut("payload").map(Value::take).ok_or(BundleError::MissingPayload)?;
        match schema.as_str() {
            SCHEMA_ROLE_V1 => Ok(Self::role(payload(content, BundleError::InvalidRole)?)),
            SCHEMA_AGENT_V1 => Ok(Self::agent(payload(content, BundleError::InvalidAgent)?)),
            SCHEMA_FLOW_V1 => Ok(Self::flow(payload(content, BundleError::InvalidFlow)?)),
            _ => Err(BundleError::UnsupportedSchema(schema)),
        }
    }

    pub(super) fn kind(&self) -> &'static str {
        match self.content {
            BundleContent::Role(_) => "role",
            BundleContent::Agent(_) => "agent",
            BundleContent::Flow(_) => "flow",
        }
    }

    pub(super) fn to_json(&self) -> Result<String, DbError> {
        match &self.content {
            BundleContent::Role(role) => self.envelope(role),
            BundleContent::Agent(agent) => self.envelope(agent),
            BundleContent::Flow(flow) => self.envelope(flow),
        }
    }

    fn envelope<T: Serialize>(&self, payload: &T) -> Result<String, DbError> {
        let envelope = BundleEnvelope {
            schema: self.schema,
            exported_at: chrono::Utc::now().to_rfc3339(),
            app_version: env!("CARGO_PKG_VERSION"),
            payload,
        };
        serde_json::to_string_pretty(&envelope).map_err(|e| BundleError::InvalidJson(e.to_string()).into())
    }
}

fn payload<T: DeserializeOwned>(value: Value, invalid: fn(String) -> BundleError) -> Result<T, BundleError> {
    serde_json::from_value(value).map_err(|e| invalid(e.to_string()))
}
