import type { CatalogEntry } from './catalogEntry'

export const ALL_GROUPS_FILTER = '__all__'
export const UNGROUPED_FILTER = '__ungrouped__'

export function isCustomGroupFilter(filter: string): boolean {
  return filter !== ALL_GROUPS_FILTER && filter !== UNGROUPED_FILTER
}

// Planos não têm grupo: aparecem em "sem grupo" e somem quando um grupo próprio está escolhido.
export function inGroupFilter(entry: CatalogEntry, filter: string): boolean {
  if (filter === ALL_GROUPS_FILTER) return true
  if (filter === UNGROUPED_FILTER) return entry.document ? !entry.document.groupId : true
  return entry.document?.groupId === filter
}
