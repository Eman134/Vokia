export interface AgentSection {
  id: string
  name: string
  collapsed?: boolean
}

export interface AgentSectionsState {
  sections: AgentSection[]
  assignments: Record<string, string>
  uncategorizedCollapsed?: boolean
  defaultSeeded?: boolean
}

export interface GroupedAgentSection<T> {
  id: string | null
  name: string | null
  collapsed: boolean
  agents: T[]
}

export const AGENT_SECTIONS_STORAGE_KEY = 'vokia.agents.sections.v1'
export const SECTION_NAME_MAX_CHARS = 40
export const VOKIA_SECTION_ID = 'time-padrao'
export const VOKIA_SECTION_NAME = 'Vokia'
const PINNED_AGENT_IDS: readonly string[] = ['ember', 'advisor']

export function isPinnedAgent(agentId: string): boolean {
  return PINNED_AGENT_IDS.includes(agentId)
}

// Espelha o backend: a seção Vokia sempre existe e Ember e Advisor nunca saem dela.
function pinVokiaSection(state: AgentSectionsState): AgentSectionsState {
  const team = state.sections.find((section) => section.id === VOKIA_SECTION_ID)
  const pinned: AgentSection = { id: VOKIA_SECTION_ID, name: VOKIA_SECTION_NAME, collapsed: Boolean(team?.collapsed) }
  return {
    ...state,
    sections: team ? state.sections.map((section) => (section === team ? pinned : section)) : [pinned, ...state.sections],
    assignments: { ...state.assignments, ...Object.fromEntries(PINNED_AGENT_IDS.map((id) => [id, VOKIA_SECTION_ID])) },
  }
}

export function hasUserSections(state: AgentSectionsState): boolean {
  return state.sections.some((section) => section.id !== VOKIA_SECTION_ID) || Object.keys(state.assignments).some((id) => !isPinnedAgent(id))
}

export function emptySectionsState(): AgentSectionsState {
  return pinVokiaSection({
    sections: [],
    assignments: {},
    uncategorizedCollapsed: false,
    defaultSeeded: false,
  })
}

export function normalizeSectionName(raw: string): string {
  return raw.trim().replace(/\s+/g, ' ').slice(0, SECTION_NAME_MAX_CHARS)
}

export function makeSectionId(name: string, existingIds: ReadonlySet<string>): string {
  const slug =
    name
      .normalize('NFD')
      .replace(/\p{M}/gu, '')
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-+|-+$/g, '') || 'secao'
  let candidate = slug
  let index = 2
  while (existingIds.has(candidate)) {
    candidate = `${slug}-${index}`
    index += 1
  }
  return candidate
}

export function sanitizeSectionsState(raw: unknown): AgentSectionsState {
  if (typeof raw !== 'object' || raw === null) return emptySectionsState()
  const record = raw as Partial<AgentSectionsState>
  const sections: AgentSection[] = []
  const validIds = new Set<string>()
  if (Array.isArray(record.sections)) {
    for (const item of record.sections) {
      if (typeof item !== 'object' || item === null) continue
      const id = typeof item.id === 'string' ? item.id.trim() : ''
      const name = typeof item.name === 'string' ? normalizeSectionName(item.name) : ''
      if (!id || !name || validIds.has(id)) continue
      validIds.add(id)
      sections.push({
        id,
        name,
        collapsed: Boolean(item.collapsed),
      })
    }
  }
  const assignments: Record<string, string> = {}
  if (typeof record.assignments === 'object' && record.assignments !== null) {
    for (const [agentId, sectionId] of Object.entries(record.assignments)) {
      if (typeof sectionId === 'string' && validIds.has(sectionId)) {
        assignments[agentId] = sectionId
      }
    }
  }
  return pinVokiaSection({
    sections,
    assignments,
    uncategorizedCollapsed: Boolean(record.uncategorizedCollapsed),
    defaultSeeded: Boolean(record.defaultSeeded),
  })
}

export function readStoredSections(storage: Pick<Storage, 'getItem'> | null = defaultStorage()): AgentSectionsState {
  if (!storage) return emptySectionsState()
  try {
    const raw = storage.getItem(AGENT_SECTIONS_STORAGE_KEY)
    if (!raw) return emptySectionsState()
    return sanitizeSectionsState(JSON.parse(raw))
  } catch {
    return emptySectionsState()
  }
}

export function writeStoredSections(
  state: AgentSectionsState,
  storage: Pick<Storage, 'setItem'> | null = defaultStorage(),
): void {
  if (!storage) return
  try {
    storage.setItem(AGENT_SECTIONS_STORAGE_KEY, JSON.stringify(state))
  } catch {
    // Ignora falha de quota/acesso ao localStorage: mantém o estado em memória.
  }
}

function defaultStorage(): Storage | null {
  return typeof localStorage !== 'undefined' ? localStorage : null
}

export function groupAgentsBySection<T extends { id: string }>(
  agents: readonly T[],
  state: AgentSectionsState,
  options: { searching?: boolean; keepEmptyUncategorized?: boolean } = {},
): GroupedAgentSection<T>[] {
  const buckets = new Map<string, T[]>()
  for (const section of state.sections) {
    buckets.set(section.id, [])
  }
  const uncategorized: T[] = []

  for (const agent of agents) {
    const targetId = state.assignments[agent.id]
    const bucket = targetId ? buckets.get(targetId) : undefined
    if (bucket) {
      bucket.push(agent)
    } else {
      uncategorized.push(agent)
    }
  }

  const searching = Boolean(options.searching)
  const groups: GroupedAgentSection<T>[] = []
  for (const section of state.sections) {
    const list = buckets.get(section.id) ?? []
    if (searching && list.length === 0) continue
    groups.push({
      id: section.id,
      name: section.name,
      collapsed: searching ? false : Boolean(section.collapsed),
      agents: list,
    })
  }

  if (uncategorized.length > 0 || (options.keepEmptyUncategorized && !searching)) {
    groups.push({
      id: null,
      name: null,
      collapsed: searching ? false : Boolean(state.uncategorizedCollapsed),
      agents: uncategorized,
    })
  }

  return groups
}
