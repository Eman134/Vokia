import { currentLocale, t } from '../../i18n'
import { effectiveLastActivityAt } from './backlogFilters'
import type { BacklogItem } from './backlogTypes'
import {
  DONE_GROUP_OLDER_LABEL,
  DONE_GROUP_TODAY_LABEL,
  DONE_GROUP_WEEK_LABEL,
} from './tasksPageCopy'

export const DONE_RECENT_LIMIT = 10

const MINUTE_MS = 60_000
const HOUR_MS = 60 * MINUTE_MS
const DAY_MS = 24 * HOUR_MS
const WEEK_DAYS = 7
const DONE_COLLAPSED_STORAGE_PREFIX = 'vokia.tasks.doneCollapsed.'

export type DoneGroupKey = 'today' | 'week' | 'older'

export interface DoneGroup {
  key: DoneGroupKey
  label: string
  items: BacklogItem[]
  defaultCollapsed: boolean
}

export interface DoneGroupingResult {
  groups: DoneGroup[]
  totalCount: number
  visibleCount: number
  hiddenCount: number
  hasMore: boolean
}

export function effectiveClosedAt(item: BacklogItem): number | null {
  if (typeof item.closedAt === 'number' && Number.isFinite(item.closedAt)) {
    return item.closedAt
  }
  return effectiveLastActivityAt(item)
}

export function formatRelativeClosedAt(ms: number | null, now: number = Date.now()): string {
  if (ms === null || !Number.isFinite(ms)) return ''
  const diff = Math.max(0, now - ms)
  if (diff < MINUTE_MS) return t('backlog.doneRelative.now')
  if (diff < HOUR_MS) return t('backlog.doneRelative.minutes', { count: Math.floor(diff / MINUTE_MS) })
  if (diff < DAY_MS) return t('backlog.doneRelative.hours', { count: Math.floor(diff / HOUR_MS) })
  if (diff < 2 * DAY_MS) return t('backlog.doneRelative.yesterday')
  if (diff < WEEK_DAYS * DAY_MS) return t('backlog.doneRelative.days', { count: Math.floor(diff / DAY_MS) })
  const date = new Date(ms)
  const day = String(date.getDate()).padStart(2, '0')
  const month = String(date.getMonth() + 1).padStart(2, '0')
  return `${day}/${month}`
}

export function formatFullClosedAt(ms: number | null): string {
  if (ms === null || !Number.isFinite(ms)) return ''
  return new Date(ms).toLocaleString(currentLocale())
}

export function groupDoneItems(
  items: readonly BacklogItem[],
  now: number = Date.now(),
  showAll: boolean = false,
): DoneGroupingResult {
  const sorted = [...items].sort((a, b) => {
    const aTime = effectiveClosedAt(a) ?? -Infinity
    const bTime = effectiveClosedAt(b) ?? -Infinity
    return bTime - aTime
  })

  const totalCount = sorted.length
  const visible = showAll ? sorted : sorted.slice(0, DONE_RECENT_LIMIT)
  const hiddenCount = Math.max(0, totalCount - visible.length)

  const startOfToday = new Date(now)
  startOfToday.setHours(0, 0, 0, 0)
  const todayStartMs = startOfToday.getTime()
  const weekStartMs = now - WEEK_DAYS * DAY_MS

  const todayItems: BacklogItem[] = []
  const weekItems: BacklogItem[] = []
  const olderItems: BacklogItem[] = []

  for (const item of visible) {
    const closedMs = effectiveClosedAt(item)
    if (closedMs !== null && closedMs >= todayStartMs) {
      todayItems.push(item)
    } else if (closedMs !== null && closedMs >= weekStartMs) {
      weekItems.push(item)
    } else {
      olderItems.push(item)
    }
  }

  const groups: DoneGroup[] = []
  if (todayItems.length > 0) {
    groups.push({
      key: 'today',
      label: DONE_GROUP_TODAY_LABEL,
      items: todayItems,
      defaultCollapsed: false,
    })
  }
  if (weekItems.length > 0) {
    groups.push({
      key: 'week',
      label: DONE_GROUP_WEEK_LABEL,
      items: weekItems,
      defaultCollapsed: false,
    })
  }
  if (olderItems.length > 0) {
    groups.push({
      key: 'older',
      label: `${DONE_GROUP_OLDER_LABEL} (${olderItems.length})`,
      items: olderItems,
      defaultCollapsed: true,
    })
  }

  return {
    groups,
    totalCount,
    visibleCount: visible.length,
    hiddenCount,
    hasMore: hiddenCount > 0,
  }
}

function doneCollapsedStorageKey(projectId: number | string): string {
  return `${DONE_COLLAPSED_STORAGE_PREFIX}${projectId}`
}

export function readDoneCollapsed(projectId: number | string): boolean {
  try {
    return localStorage.getItem(doneCollapsedStorageKey(projectId)) === 'true'
  } catch {
    return false
  }
}

export function writeDoneCollapsed(projectId: number | string, collapsed: boolean): void {
  try {
    localStorage.setItem(doneCollapsedStorageKey(projectId), collapsed ? 'true' : 'false')
  } catch {
    // Sem armazenamento, a escolha vale só nesta sessão.
  }
}
