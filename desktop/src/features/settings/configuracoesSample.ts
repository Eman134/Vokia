import { i18n } from '../../i18n'
import { ACTION_BAR_SECTION, GENERAL_SECTION, PRIVACY_SECTION, UPDATES_SECTION } from './catalog/appSections'
import { MCP_SECTION, PROVIDERS_SECTION, SEARCH_SECTION, TRANSCRIPTION_SECTION } from './catalog/aiSections'
import { ADVISOR_SECTION, EXECUTION_SECTION, MEMORY_SKILLS_SECTION, PERMISSIONS_SECTION, USAGE_LIMITS_SECTION } from './catalog/flowSections'
import { SECTION_IDS, type SettingsSectionData } from './catalog/settingsCatalogTypes'

export type { SettingsAction, SettingsActionId, SettingsControl, SettingsItem, SettingsPanelEditor } from './catalog/settingsCatalogTypes'

const t = (key: string) => i18n.global.t(key)

export const GENERAL_SECTION_TITLE = SECTION_IDS.general
export const PROJECTS_SECTION_TITLE = SECTION_IDS.projects
export const PROVIDERS_SECTION_TITLE = SECTION_IDS.providers
export const SEARCH_SECTION_TITLE = SECTION_IDS.search
export const MCP_SECTION_TITLE = SECTION_IDS.mcp
export const ADVISOR_SECTION_TITLE = SECTION_IDS.advisor
export const TRANSCRIPTION_SECTION_TITLE = SECTION_IDS.transcription
export const PERMISSIONS_SECTION_TITLE = SECTION_IDS.permissions

const SECTION_LABEL_KEYS: Record<string, string> = Object.fromEntries(
  Object.entries(SECTION_IDS).map(([name, id]) => [id, `settings.sectionNames.${name}`]),
)

export function settingsSectionLabel(sectionId: string): string {
  const key = SECTION_LABEL_KEYS[sectionId]
  return key ? t(key) : sectionId
}

export interface SettingsNavGroup {
  readonly label: string
  sections: readonly string[]
}

function navGroup(labelKey: string, sections: readonly string[]): SettingsNavGroup {
  return {
    get label() {
      return t(labelKey)
    },
    sections,
  }
}

export const SETTINGS_NAV_GROUPS: readonly SettingsNavGroup[] = [
  navGroup('settings.groups.app', [SECTION_IDS.general, SECTION_IDS.projects, SECTION_IDS.actionBar, SECTION_IDS.updates, SECTION_IDS.privacy]),
  navGroup('settings.groups.aiProviders', [SECTION_IDS.providers, SECTION_IDS.search, SECTION_IDS.mcp, SECTION_IDS.transcription]),
  navGroup('settings.groups.flowSecurity', [SECTION_IDS.execution, SECTION_IDS.permissions, SECTION_IDS.advisor, SECTION_IDS.memorySkills, SECTION_IDS.usageLimits]),
]

// A ordem aqui é a da busca: seções mais procuradas primeiro.
export const SETTINGS_SECTIONS: readonly SettingsSectionData[] = [
  GENERAL_SECTION,
  PROVIDERS_SECTION,
  EXECUTION_SECTION,
  PERMISSIONS_SECTION,
  ACTION_BAR_SECTION,
  MEMORY_SKILLS_SECTION,
  USAGE_LIMITS_SECTION,
  UPDATES_SECTION,
  ADVISOR_SECTION,
  SEARCH_SECTION,
  MCP_SECTION,
  TRANSCRIPTION_SECTION,
  PRIVACY_SECTION,
]
