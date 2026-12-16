import { t } from '../../../i18n'
import type { AppPage } from '../../../shell/railNav'
import type { SearchKind } from '../searchApi'

export type SearchFilterChip = 'all' | 'actions' | 'projects' | 'agents' | 'cards' | 'artifacts' | 'memories' | 'messages'

export type PaletteGroupId = 'recent' | 'actions' | 'projects' | 'agents' | 'cards' | 'artifacts' | 'memories' | 'messages'

export type PaletteItemTarget =
  | { kind: 'action'; actionId: string }
  | { kind: 'page'; page: AppPage }
  | { kind: 'settings'; section: string }
  | { kind: 'providers'; providerId?: string }
  | { kind: 'project'; projectId: number }
  | { kind: 'agent'; agentId: string }
  | { kind: 'card'; projectId: number; itemId: string }
  | { kind: 'plan'; projectId: number; itemId: string }
  | { kind: 'artifact'; projectId: number; artifactId: string }
  | { kind: 'memory'; text: string }
  | { kind: 'message'; projectId: number; timestamp: number; fromAgent: string; text: string; channelId?: number; itemId?: string }

export interface PaletteItem {
  key: string
  group: PaletteGroupId
  badge: string
  title: string
  subtitle?: string
  snippet?: string
  projectName?: string
  keywords?: string
  target: PaletteItemTarget
}

export interface PaletteGroup {
  id: PaletteGroupId
  label: string
  items: PaletteItem[]
  total: number
  nextCursor?: string
  backendKind?: SearchKind
}

export interface FilterChipOption {
  id: SearchFilterChip
  label: string
  prefix?: string
}

export const FILTER_CHIPS: readonly FilterChipOption[] = [
  { id: 'all', get label() { return t('search.chips.all') } },
  { id: 'actions', get label() { return t('search.chips.actions') }, prefix: '>' },
  { id: 'projects', get label() { return t('search.chips.projects') } },
  { id: 'agents', get label() { return t('search.chips.agents') }, prefix: '@' },
  { id: 'cards', get label() { return t('search.chips.cards') }, prefix: '#' },
  { id: 'artifacts', get label() { return t('search.chips.artifacts') } },
  { id: 'memories', get label() { return t('search.chips.memories') } },
  { id: 'messages', get label() { return t('search.chips.messages') } },
]

export const GROUP_LABELS: Record<PaletteGroupId, string> = {
  get recent() { return t('search.groups.recent') },
  get actions() { return t('search.groups.actions') },
  get projects() { return t('search.groups.projects') },
  get agents() { return t('search.groups.agents') },
  get cards() { return t('search.groups.cards') },
  get artifacts() { return t('search.groups.artifacts') },
  get memories() { return t('search.groups.memories') },
  get messages() { return t('search.groups.messages') },
}
