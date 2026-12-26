import type { ReasoningEffort } from '../../team/teamApi'
import type { EphemeralMember } from './ephemeralApi'

export const MAX_RECENT_TARGETS = 8
const RECENT_STORAGE_KEY = 'vokia.recentTargets.v1'

export interface RecentTargetEntry {
  key: string
  kind: 'team' | 'agent' | 'model'
  label: string
  subtitle?: string
  providerId: string | null
  model: string | null
  effort: ReasoningEffort | null
  members: EphemeralMember[]
}

export function loadRecentTargets(): RecentTargetEntry[] {
  if (typeof localStorage === 'undefined') return []
  try {
    const raw = localStorage.getItem(RECENT_STORAGE_KEY)
    if (!raw) return []
    const parsed = JSON.parse(raw)
    return Array.isArray(parsed) ? parsed.slice(0, MAX_RECENT_TARGETS) : []
  } catch {
    return []
  }
}

export function saveRecentTargets(entries: RecentTargetEntry[]): void {
  if (typeof localStorage === 'undefined') return
  try {
    localStorage.setItem(RECENT_STORAGE_KEY, JSON.stringify(entries))
  } catch {
    // Ignora falha de quota/storage privado.
  }
}

export function upsertRecentTarget(
  current: readonly RecentTargetEntry[],
  entry: RecentTargetEntry,
): RecentTargetEntry[] {
  return [entry, ...current.filter((item) => item.key !== entry.key)].slice(0, MAX_RECENT_TARGETS)
}

export function updateRecentModelEffort(
  current: readonly RecentTargetEntry[],
  providerId: string,
  model: string,
  effort: ReasoningEffort,
): RecentTargetEntry[] {
  const key = `model:${providerId}:${model}`
  return current.map((item) => (item.key === key ? { ...item, effort } : item))
}
