import type { BacklogItem } from './backlogTypes'

export interface TriageTimeEntry {
  type?: string
  itemId?: string | null
  time?: number
}

/**
 * Ordena itens em triagem do mais antigo para o mais recente (mais recente embaixo),
 * considerando `lastActivityAt` e a última entrada no feed.
 */
export function sortTriageItems(
  items: readonly BacklogItem[],
  entries: readonly TriageTimeEntry[],
): BacklogItem[] {
  const latestByItem = new Map<string, number>()
  for (const entry of entries) {
    if (!entry.itemId || typeof entry.time !== 'number') continue
    const prev = latestByItem.get(entry.itemId) ?? 0
    if (entry.time > prev) latestByItem.set(entry.itemId, entry.time)
  }
  const activityOf = (item: BacklogItem): number =>
    Math.max(item.lastActivityAt ?? 0, latestByItem.get(item.id) ?? 0)
  return [...items].sort((a, b) => activityOf(a) - activityOf(b))
}
