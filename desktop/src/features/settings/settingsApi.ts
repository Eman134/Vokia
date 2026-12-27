import { invoke } from '@tauri-apps/api/core'
import { t } from '../../i18n'

const GET_SETTINGS_COMMAND = 'get_settings'
const SET_SETTING_COMMAND = 'set_setting'
const ERASE_ALL_DATA_COMMAND = 'erase_all_data'

export const THEME_SETTING_KEY = 'theme'
export const APP_LANGUAGE_SETTING_KEY = 'app_language'
export const AVATAR_PROFILES_SETTING_KEY = 'avatar_profiles'
export const USER_NAME_SETTING_KEY = 'user_name'
export const USER_AVATAR_SETTING_KEY = 'user_avatar'
export const ACTIVE_LLM_SETTING_KEY = 'active_llm'
export const LLM_FALLBACK_SETTING_KEY = 'llm_fallback'
export const AUTO_PAUSE_ON_LIMIT_SETTING_KEY = 'auto_pause_on_limit'
export const USAGE_PAUSE_THRESHOLD_SETTING_KEY = 'usage_pause_threshold'
export const AUTO_COMPACT_PERCENT_SETTING_KEY = 'auto_compact_percent'
export const TURN_USAGE_ALERT_SETTING_KEY = 'turn_usage_alert_tokens'
export const CONTINUATION_ENABLED_SETTING_KEY = 'continuationEnabled'
export const CONTINUATION_MAX_COUNT_SETTING_KEY = 'continuationMaxCount'
export const WEB_SEARCH_SETTING_KEY = 'web_search'
export const LEARNING_MODE_SETTING_KEY = 'learning_mode'
export const LEARNING_TURN_CADENCE_SETTING_KEY = 'learning_turn_cadence'
export const MEMORY_GRAPH_DETAIL_SETTING_KEY = 'memory_graph_detail'
export const ARTIFACT_TRIAGE_OPEN_SETTING_KEY = 'artifact_triage_open'
export const NOTIFICATIONS_ENABLED_SETTING_KEY = 'notifications_enabled'
export const PROVIDER_AUTO_UPDATE_SETTING_KEY = 'provider_auto_update'
export const TERMINAL_HIBERNATION_SETTING_KEY = 'terminal_hibernation_minutes'
export const PROVIDER_AUTO_UPDATE_BLOCKED_SETTING_KEY = 'provider_auto_update_blocked'
export const MOMENTS_CONFIG_SETTING_KEY = 'moments_config'
export const GUIDED_TOUR_STATE_SETTING_KEY = 'guided_tour_state'
export const AWAKE_CONFIG_SETTING_KEY = 'awake_config'
export const BYPASS_WARNING_ACK_SETTING_KEY = 'bypass_warning_acknowledged'
export const DEFAULT_EXECUTION_MODE_SETTING_KEY = 'default_execution_mode'
export const PROJECT_EXECUTION_MODES_SETTING_KEY = 'project_execution_modes'
export const UPDATER_STATE_SETTING_KEY = 'updater_state'
export const SHELL_LAYOUT_SETTING_KEY = 'shell_layout'

export type WebSearchMode = 'auxiliary_provider' | 'mcp_connector' | 'disabled'

export interface McpSearchConnectorConfig {
  preset?: string | null
  serverName: string
  command: string
  args: string[]
  url?: string | null
  toolName?: string | null
  env: Record<string, string>
}

export interface WebSearchSettings {
  mode: WebSearchMode
  auxiliaryProviderId?: string | null
  mcpConnector?: McpSearchConnectorConfig | null
}

export interface McpSearchPreset {
  id: string
  readonly label: string
  serverName: string
  command: string
  args: string[]
  url?: string
  toolName: string
  envHint?: string
}

export const MCP_SEARCH_PRESETS: readonly McpSearchPreset[] = [
  {
    id: 'context7',
    get label() {
      return t('settings.webSearch.context7Label')
    },
    serverName: 'context7',
    command: 'npx',
    args: ['-y', '@upstash/context7-mcp'],
    toolName: 'query-docs',
  },
  {
    id: 'brave',
    label: 'Brave Search',
    serverName: 'brave-search',
    command: 'npx',
    args: ['-y', '@modelcontextprotocol/server-brave-search'],
    toolName: 'brave_web_search',
    envHint: 'BRAVE_API_KEY',
  },
  {
    id: 'exa',
    label: 'Exa Search',
    serverName: 'exa',
    command: 'npx',
    args: ['-y', 'exa-mcp-server'],
    toolName: 'web_search_exa',
    envHint: 'EXA_API_KEY',
  },
  {
    id: 'firecrawl',
    label: 'Firecrawl',
    serverName: 'firecrawl',
    command: '',
    args: [],
    url: 'https://mcp.firecrawl.dev/v2/mcp',
    toolName: 'firecrawl_search',
  },
  {
    id: 'tavily',
    label: 'Tavily Search',
    serverName: 'tavily',
    command: 'npx',
    args: ['-y', 'tavily-mcp'],
    toolName: 'tavily-search',
    envHint: 'TAVILY_API_KEY',
  },
]

export function fetchSettings(): Promise<Record<string, string>> {
  return invoke<Record<string, string>>(GET_SETTINGS_COMMAND)
}

export function saveSetting(key: string, value: string): Promise<void> {
  return invoke<void>(SET_SETTING_COMMAND, { key, value })
}

export function eraseAllData(): Promise<void> {
  return invoke<void>(ERASE_ALL_DATA_COMMAND)
}
