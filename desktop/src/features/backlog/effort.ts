import { t } from '../../i18n'

export type FibonacciEffort = 1 | 2 | 3 | 5 | 8 | 13

export interface EffortMeta {
  level: FibonacciEffort
  label: string
  humanLabel: string
  humanDurationMs: number
  barClass: string
  badgeClass: string
}

const MINUTE_MS = 60_000
const HOUR_MS = 60 * MINUTE_MS

export const FIBONACCI_EFFORT_META: readonly EffortMeta[] = [
  {
    level: 1,
    get label() { return t('backlog.effort.trivial') },
    humanLabel: '~30m',
    humanDurationMs: 30 * MINUTE_MS,
    barClass: 'bg-muted/45',
    badgeClass: 'border-line bg-surface-2 text-muted',
  },
  {
    level: 2,
    get label() { return t('backlog.effort.low') },
    humanLabel: '~2h',
    humanDurationMs: 2 * HOUR_MS,
    barClass: 'bg-ok/75',
    badgeClass: 'border-ok/35 bg-surface-2 text-ok',
  },
  {
    level: 3,
    get label() { return t('backlog.effort.medium') },
    humanLabel: '~4h',
    humanDurationMs: 4 * HOUR_MS,
    barClass: 'bg-accent/70',
    badgeClass: 'border-accent/35 bg-accent-soft text-accent',
  },
  {
    level: 5,
    get label() { return t('backlog.effort.high') },
    humanLabel: '~8h',
    humanDurationMs: 8 * HOUR_MS,
    barClass: 'bg-accent',
    badgeClass: 'border-accent/50 bg-accent-soft text-accent',
  },
  {
    level: 8,
    get label() { return t('backlog.effort.veryHigh') },
    humanLabel: '~20h',
    humanDurationMs: 20 * HOUR_MS,
    barClass: 'bg-warn',
    badgeClass: 'border-warn/40 bg-warn-soft text-warn-text',
  },
  {
    level: 13,
    get label() { return t('backlog.effort.epic') },
    humanLabel: '~40h',
    humanDurationMs: 40 * HOUR_MS,
    barClass: 'bg-danger',
    badgeClass: 'border-danger/40 bg-surface-2 text-danger',
  },
]

export function effortMetaFor(level: number | null | undefined): EffortMeta | null {
  if (level === null || level === undefined) return null
  return FIBONACCI_EFFORT_META.find((item) => item.level === level) ?? null
}

export function estimateEffortFromUsage(
  totalTokens: number,
  durationMs: number,
  turns: number,
): EffortMeta {
  const tokenUnits = totalTokens / 250_000
  const durationUnits = durationMs / MINUTE_MS
  const turnUnits = turns / 2
  const score = tokenUnits * 0.5 + durationUnits * 0.3 + turnUnits * 0.2
  if (score < 0.8) return FIBONACCI_EFFORT_META[0]
  if (score < 2.2) return FIBONACCI_EFFORT_META[1]
  if (score < 6) return FIBONACCI_EFFORT_META[2]
  if (score < 16) return FIBONACCI_EFFORT_META[3]
  if (score < 40) return FIBONACCI_EFFORT_META[4]
  return FIBONACCI_EFFORT_META[5]
}
