use crate::i18n::{format, Locale};
use crate::orchestrator::error::FlowError;
use crate::providers::{ProviderConfig, ProviderProtocol, ProviderRegistry, ToolTransport};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::orchestrator) enum ProviderAdapter {
    Claude(ProviderConfig),
    CodexAppServer(ProviderConfig),
    Codex(ProviderConfig),
    Acp(ProviderConfig),
    OpenCode(ProviderConfig),
    Antigravity(ProviderConfig),
    Generic(Box<ProviderConfig>),
}

impl ProviderAdapter {
    pub(in crate::orchestrator) fn from_config(config: ProviderConfig) -> Self {
        match config.protocol {
            ProviderProtocol::ClaudeLive => Self::Claude(config),
            ProviderProtocol::CodexAppServer => Self::CodexAppServer(config),
            ProviderProtocol::CodexJsonl => Self::Codex(config),
            ProviderProtocol::Acp => Self::Acp(config),
            ProviderProtocol::OpenCodeJson => Self::OpenCode(config),
            ProviderProtocol::AntigravityStream => Self::Antigravity(config),
            ProviderProtocol::GenericCli => Self::Generic(Box::new(config)),
        }
    }

    pub(in crate::orchestrator) fn from_cli(
        locale: Locale,
        cli: &str,
        providers: &ProviderRegistry,
    ) -> Result<Self, FlowError> {
        let config = providers.get(cli).map_err(|_| {
            FlowError::CliUnavailable(format(locale, "adapters.unknownProvider", &[("cli", cli)]))
        })?;
        Ok(Self::from_config(config))
    }

    pub(in crate::orchestrator) fn config(&self) -> &ProviderConfig {
        match self {
            Self::Claude(config)
            | Self::CodexAppServer(config)
            | Self::Codex(config)
            | Self::Acp(config)
            | Self::OpenCode(config)
            | Self::Antigravity(config) => config,
            Self::Generic(config) => config,
        }
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::orchestrator) fn supports_mcp(&self) -> bool {
        self.config().supports_mcp
    }

    pub(in crate::orchestrator) fn tool_transport(&self) -> ToolTransport {
        self.config().effective_tool_transport()
    }

    pub(in crate::orchestrator) fn has_tools(&self) -> bool {
        self.config().has_tools()
    }

    // Recebem mensagem no meio do turno: stdin no Claude, `turn/steer` no Codex e o steering do ACP.
    pub(in crate::orchestrator) fn supports_steer(&self) -> bool {
        matches!(self, Self::Claude(_) | Self::CodexAppServer(_) | Self::Acp(_))
    }

    // Nos demais protocolos as instruções do agente vão no texto da primeira mensagem.
    pub(in crate::orchestrator) fn sends_role_apart(&self) -> bool {
        matches!(self, Self::Claude(_) | Self::CodexAppServer(_))
    }

    pub(in crate::orchestrator) fn supports_live_session(&self) -> bool {
        matches!(
            self,
            Self::Claude(_) | Self::CodexAppServer(_) | Self::Acp(_)
        )
    }
}
