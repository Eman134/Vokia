import type { Sprint } from '../backlogTypes'

const DAY_MS = 24 * 60 * 60 * 1000

export type DueBadgeTone = 'muted' | 'warn' | 'danger'

export interface DueStatus {
  kind: 'dueToday' | 'daysLeft' | 'overdue'
  days: number
  tone: DueBadgeTone
}

export function toDateInput(ms: number | null | undefined): string {
  if (!ms) return ''
  const date = new Date(ms)
  const year = date.getFullYear()
  const month = String(date.getMonth() + 1).padStart(2, '0')
  const day = String(date.getDate()).padStart(2, '0')
  return `${year}-${month}-${day}`
}

export function fromDateInput(value: string, endOfDay = false): number | null {
  const trimmed = value.trim()
  if (!trimmed) return null
  const [year, month, day] = trimmed.split('-').map(Number)
  if (!year || !month || !day) return null
  return endOfDay
    ? new Date(year, month - 1, day, 23, 59, 59, 999).getTime()
    : new Date(year, month - 1, day, 0, 0, 0, 0).getTime()
}

export function todayDateInput(now: Date = new Date()): string {
  return toDateInput(now.getTime())
}

export function addDaysDateInput(days: number, base: Date = new Date()): string {
  const target = new Date(base.getFullYear(), base.getMonth(), base.getDate() + days)
  return toDateInput(target.getTime())
}

export function endOfMonthDateInput(base: Date = new Date()): string {
  const target = new Date(base.getFullYear(), base.getMonth() + 1, 0)
  return toDateInput(target.getTime())
}

export function formatMilestoneDateRange(
  milestone: Pick<Sprint, 'startsAt' | 'endsAt'>,
  locale: string,
  labels: { fromDate: (date: string) => string; untilDate: (date: string) => string },
): string | null {
  if (!milestone.startsAt && !milestone.endsAt) return null
  const fmt = (ms: number) => new Date(ms).toLocaleDateString(locale, { day: '2-digit', month: '2-digit' })
  if (milestone.startsAt && milestone.endsAt) return `${fmt(milestone.startsAt)} – ${fmt(milestone.endsAt)}`
  if (milestone.startsAt) return labels.fromDate(fmt(milestone.startsAt))
  return labels.untilDate(fmt(milestone.endsAt!))
}

export function milestoneProgressPercent(milestone: Pick<Sprint, 'doneItems' | 'totalItems'>): number {
  if (milestone.totalItems <= 0) return 0
  return Math.round((milestone.doneItems / milestone.totalItems) * 100)
}

export function milestoneDueStatus(
  milestone: Pick<Sprint, 'endsAt' | 'status'>,
  now: number = Date.now(),
): DueStatus | null {
  if (!milestone.endsAt || milestone.status === 'encerrada') return null
  const todayStart = new Date(now)
  todayStart.setHours(0, 0, 0, 0)
  const endDay = new Date(milestone.endsAt)
  endDay.setHours(0, 0, 0, 0)
  const diffDays = Math.round((endDay.getTime() - todayStart.getTime()) / DAY_MS)

  if (diffDays < 0) return { kind: 'overdue', days: Math.abs(diffDays), tone: 'danger' }
  if (diffDays === 0) return { kind: 'dueToday', days: 0, tone: 'warn' }
  return { kind: 'daysLeft', days: diffDays, tone: diffDays <= 3 ? 'warn' : 'muted' }
}
