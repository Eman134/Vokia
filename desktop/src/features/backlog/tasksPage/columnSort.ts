import { effectiveLastActivityAt } from '../backlogFilters'
import type { BacklogColumn, BacklogItem } from '../backlogTypes'

export type ColumnSortKey =
  | 'default'
  | 'title-asc'
  | 'title-desc'
  | 'id-asc'
  | 'id-desc'
  | 'priority'
  | 'progress'
  | 'activity-desc'
  | 'interactions-desc'

type Translate = (key: string) => string

const SORT_LABEL_KEY: Record<ColumnSortKey, string> = {
  default: 'backlog.page.sortDefault',
  'id-desc': 'backlog.page.sortIdDesc',
  'activity-desc': 'backlog.page.sortActivityDesc',
  'interactions-desc': 'backlog.page.sortInteractionsDesc',
  'id-asc': 'backlog.page.sortIdAsc',
  'title-asc': 'backlog.page.sortTitleAsc',
  'title-desc': 'backlog.page.sortTitleDesc',
  priority: 'backlog.page.sortPriority',
  progress: 'backlog.page.sortProgress',
}

// Prioridade livre digitada pelo usuário ou pelo agente, em português ou inglês.
const PRIORITY_RANK: Record<string, number> = {
  alta: 0, high: 0, p0: 0, p1: 0,
  media: 1, 'média': 1, medium: 1, p2: 1,
  baixa: 2, low: 2, p3: 2,
}
const UNKNOWN_PRIORITY_RANK = 3
const NO_CHILDREN_PROGRESS = -1

export function sortOptions(t: Translate): { value: ColumnSortKey; label: string }[] {
  return (Object.keys(SORT_LABEL_KEY) as ColumnSortKey[]).map((value) => ({ value, label: t(SORT_LABEL_KEY[value]) }))
}

export function sortLabel(t: Translate, key: ColumnSortKey): string {
  return t(SORT_LABEL_KEY[key])
}

export function defaultColumnSort(): Record<BacklogColumn, ColumnSortKey> {
  return { Backlog: 'default', Ready: 'default', 'In progress': 'default', 'In review': 'default', Done: 'default' }
}

function priorityRank(priority: string | undefined): number {
  return PRIORITY_RANK[priority?.trim().toLowerCase() ?? ''] ?? UNKNOWN_PRIORITY_RANK
}

function progressRatio(item: BacklogItem): number {
  if (!item.children || item.children.total === 0) return NO_CHILDREN_PROGRESS
  return item.children.done / item.children.total
}

function comparator(key: ColumnSortKey, locale: string): ((a: BacklogItem, b: BacklogItem) => number) | null {
  const code = (item: BacklogItem) => item.publicId ?? item.id
  switch (key) {
    case 'title-asc':
      return (a, b) => a.title.localeCompare(b.title, locale)
    case 'title-desc':
      return (a, b) => b.title.localeCompare(a.title, locale)
    case 'id-asc':
      return (a, b) => code(a).localeCompare(code(b), locale, { numeric: true })
    case 'id-desc':
      return (a, b) => code(b).localeCompare(code(a), locale, { numeric: true })
    case 'priority':
      return (a, b) => priorityRank(a.priority) - priorityRank(b.priority)
    case 'progress':
      return (a, b) => progressRatio(b) - progressRatio(a)
    case 'activity-desc':
      return (a, b) => (effectiveLastActivityAt(b) ?? 0) - (effectiveLastActivityAt(a) ?? 0)
    case 'interactions-desc':
      return (a, b) => (b.interactionCount ?? 0) - (a.interactionCount ?? 0)
    default:
      return null
  }
}

// A ordem "padrão" é a manual (arrastar), guardada pelo backlog: não reordena.
export function sortCards(cards: BacklogItem[], key: ColumnSortKey, locale: string): BacklogItem[] {
  const compare = comparator(key, locale)
  return compare ? [...cards].sort(compare) : cards
}
