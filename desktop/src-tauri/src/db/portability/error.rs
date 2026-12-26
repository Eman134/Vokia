use crate::i18n::{self, Locale};

#[derive(Debug)]
pub enum BundleError {
    InvalidJson(String),
    MissingPayload,
    InvalidRole(String),
    InvalidAgent(String),
    InvalidFlow(String),
    UnsupportedSchema(String),
    Unrecognized(String),
    RoleNotFound(String),
    AgentNotFound(String),
}

impl BundleError {
    pub fn display(&self, locale: Locale) -> String {
        let (key, value) = match self {
            Self::InvalidJson(value) => ("bundleError.invalidJson", value.as_str()),
            Self::MissingPayload => ("bundleError.missingPayload", ""),
            Self::InvalidRole(value) => ("bundleError.invalidRole", value.as_str()),
            Self::InvalidAgent(value) => ("bundleError.invalidAgent", value.as_str()),
            Self::InvalidFlow(value) => ("bundleError.invalidFlow", value.as_str()),
            Self::UnsupportedSchema(value) => ("bundleError.unsupportedSchema", value.as_str()),
            Self::Unrecognized(value) => ("bundleError.unrecognized", value.as_str()),
            Self::RoleNotFound(value) => ("bundleError.roleNotFound", value.as_str()),
            Self::AgentNotFound(value) => ("bundleError.agentNotFound", value.as_str()),
        };
        i18n::format(locale, key, &[("value", value)])
    }
}
