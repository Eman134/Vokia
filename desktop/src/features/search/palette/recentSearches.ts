import type { PaletteItem, PaletteItemTarget } from './paletteTypes'

const RECENT_STORAGE_KEY = 'vokia:global-search:recent'
const MAX_RECENTS = 6
export const RECENT_KEY_PREFIX = 'recent:'

export interface RecentSearchEntry {
  key: string
  badge: string
  title: string
  subtitle?: string
  projectName?: string
  target: PaletteItemTarget
}

export function readRecents(): RecentSearchEntry[] {
  try {
    const raw = window.localStorage.getItem(RECENT_STORAGE_KEY)
    if (!raw) return []
    const parsed: unknown = JSON.parse(raw)
    return Array.isArray(parsed) ? (parsed.slice(0, MAX_RECENTS) as RecentSearchEntry[]) : []
  } catch {
    return []
  }
}

function writeRecents(entries: readonly RecentSearchEntry[]): void {
  try {
    window.localStorage.setItem(RECENT_STORAGE_KEY, JSON.stringify(entries.slice(0, MAX_RECENTS)))
  } catch {
    // Armazenamento indisponível não impede a busca.
  }
}

// Põe o item no topo sem repetir e grava; reabrir um recente não cria "recent:recent:...".
export function withRecent(entries: readonly RecentSearchEntry[], item: PaletteItem): RecentSearchEntry[] {
  const key = item.key.startsWith(RECENT_KEY_PREFIX) ? item.key.slice(RECENT_KEY_PREFIX.length) : item.key
  const entry: RecentSearchEntry = { key, badge: item.badge, title: item.title, subtitle: item.subtitle, projectName: item.projectName, target: item.target }
  const next = [entry, ...entries.filter((existing) => existing.key !== key)].slice(0, MAX_RECENTS)
  writeRecents(next)
  return next
}

export function recentItems(entries: readonly RecentSearchEntry[]): PaletteItem[] {
  return entries.map((entry) => ({ ...entry, key: `${RECENT_KEY_PREFIX}${entry.key}`, group: 'recent' }))
}
