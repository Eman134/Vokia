import { section } from './catalogItems'
import { SECTION_IDS } from './settingsCatalogTypes'

// Nomes de produto: iguais em qualquer idioma, servem só para a busca achar a seção de provedores.
const PROVIDER_PRODUCT_NAMES = ['Claude Code', 'Codex', 'GitHub CLI', 'Git'] as const
const TRANSCRIPTION_PRODUCT_NAMES = ['Whisper'] as const

export const PROVIDERS_SECTION = section(SECTION_IDS.providers, 'settings.sections.agents.description', [], PROVIDER_PRODUCT_NAMES)
export const PROJECTS_SECTION = section(SECTION_IDS.projects, 'settings.sections.projects.description', [])
export const SEARCH_SECTION = section(SECTION_IDS.search, 'settings.sections.search.description', [])
export const MCP_SECTION = section(SECTION_IDS.mcp, 'settings.sections.mcp.description', [])
export const TRANSCRIPTION_SECTION = section(SECTION_IDS.transcription, 'settings.sections.transcription.description', [], TRANSCRIPTION_PRODUCT_NAMES)
