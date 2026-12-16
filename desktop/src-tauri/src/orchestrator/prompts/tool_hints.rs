use crate::i18n::Locale;
use crate::i18n::TextKey;

pub(super) const WEB_SEARCH_HINT_VOKIA_CLI: TextKey = TextKey("prompts.webSearchHintVokiaCli");

pub(super) const SHELL_TOOL_HINT_MCP: TextKey = TextKey("prompts.shellToolHintMcp");

pub(super) const FIRECRAWL_HINT_VOKIA_CLI: TextKey = TextKey("prompts.firecrawlHintVokiaCli");

pub(super) const WEB_SEARCH_HINT_MCP: TextKey = TextKey("prompts.webSearchHintMcp");

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::orchestrator) enum ToolPromptMode {
    None,
    Mcp,
    VokiaCli,
}

pub(in crate::orchestrator) fn web_search_prompt_hint(
    tool_mode: ToolPromptMode,
    has_native_web_search: bool,
    web_search_configured: bool,
    locale: Locale,
) -> &'static str {
    if has_native_web_search || !web_search_configured {
        return "";
    }
    match tool_mode {
        ToolPromptMode::Mcp => WEB_SEARCH_HINT_MCP.get(locale),
        ToolPromptMode::VokiaCli => WEB_SEARCH_HINT_VOKIA_CLI.get(locale),
        ToolPromptMode::None => "",
    }
}

// No MCP a ferramenta `firecrawl` já se descreve em tools/list; só a CLI precisa do lembrete.
pub(in crate::orchestrator) fn firecrawl_prompt_hint(
    tool_mode: ToolPromptMode,
    locale: Locale,
) -> &'static str {
    match tool_mode {
        ToolPromptMode::VokiaCli => FIRECRAWL_HINT_VOKIA_CLI.get(locale),
        _ => "",
    }
}

pub(in crate::orchestrator) fn shell_prompt_hint(
    tool_mode: ToolPromptMode,
    shell: bool,
    locale: Locale,
) -> &'static str {
    if tool_mode == ToolPromptMode::Mcp && shell {
        SHELL_TOOL_HINT_MCP.get(locale)
    } else {
        ""
    }
}
