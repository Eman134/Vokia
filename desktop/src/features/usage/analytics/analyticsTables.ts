import { formatTokenCount } from '../../team/messageUsageFormat'
import type { AgentBreakdown, DailyUsage, ModelBreakdown } from '../usageAnalyticsApi'
import { formatDurationMs, formatEstimatedUsd } from '../useUsageAnalytics'
import { formatSpeedup, formatTokensPerSec, isUnpriced, NO_VALUE } from './analyticsFormat'
import type { EnrichedTask } from './taskStats'

type Translate = (key: string, values?: Record<string, unknown>) => string

interface Column {
  key: string
  title: string
  align?: 'right'
}

function columns(t: Translate, first: [string, string], rest: [string, string][]): Column[] {
  return [
    { key: first[0], title: t(first[1]) },
    ...rest.map(([key, title]) => ({ key, title: t(title), align: 'right' as const })),
  ]
}

export function agentColumns(t: Translate): Column[] {
  return columns(t, ['agent', 'usage.analytics.colAgent'], [
    ['turns', 'usage.analytics.colTurns'],
    ['input', 'usage.analytics.colInput'],
    ['cache', 'usage.analytics.colCache'],
    ['output', 'usage.analytics.colOutputThought'],
    ['cost', 'usage.analytics.colCost'],
  ])
}

export function modelColumns(t: Translate): Column[] {
  return columns(t, ['model', 'usage.analytics.colModel'], [
    ['turns', 'usage.analytics.colTurns'],
    ['tokens', 'usage.analytics.colTokens'],
    ['thought', 'usage.analytics.colThought'],
    ['cost', 'usage.analytics.colCost'],
  ])
}

export function dailyColumns(t: Translate): Column[] {
  return columns(t, ['date', 'usage.analytics.colDate'], [
    ['turns', 'usage.analytics.colTurns'],
    ['input', 'usage.analytics.colInput'],
    ['cacheRead', 'usage.analytics.colCacheRead'],
    ['cacheWrite', 'usage.analytics.colCacheWrite'],
    ['output', 'usage.analytics.colOutput'],
    ['thought', 'usage.analytics.colThought'],
    ['total', 'usage.analytics.colTotalTokens'],
    ['duration', 'usage.analytics.colDuration'],
    ['cost', 'usage.analytics.colCostEst'],
  ])
}

// O esforço vem antes das colunas numéricas e não é alinhado à direita.
export function taskColumns(t: Translate): Column[] {
  const [task, ...numeric] = columns(t, ['task', 'usage.analytics.colTask'], [
    ['turns', 'usage.analytics.colTurns'],
    ['duration', 'usage.analytics.colAiTime'],
    ['comparison', 'usage.analytics.metricHumanVsAi'],
    ['tokens', 'usage.analytics.colTokens'],
    ['rate', 'usage.analytics.colRate'],
    ['cost', 'usage.analytics.colCost'],
  ])
  return [task!, { key: 'effort', title: t('usage.analytics.colEffort') }, ...numeric]
}

export function agentRow(row: AgentBreakdown, name: string, integer: Intl.NumberFormat) {
  const output = formatTokenCount(row.outputTokens)
  return {
    agentId: row.agentId,
    agent: name,
    turns: integer.format(row.turns),
    input: formatTokenCount(row.inputTokens),
    cache: formatTokenCount(row.cachedInputTokens + row.cacheWriteTokens),
    output: row.thoughtTokens > 0 ? `${output} (+${formatTokenCount(row.thoughtTokens)})` : output,
    cost: formatEstimatedUsd(row.costUsdEstimated),
    unpriced: isUnpriced(row),
  }
}

export function modelRow(row: ModelBreakdown, provider: string, integer: Intl.NumberFormat) {
  return {
    model: row.model,
    provider,
    turns: integer.format(row.turns),
    tokens: formatTokenCount(row.totalTokens),
    thought: row.thoughtTokens > 0 ? formatTokenCount(row.thoughtTokens) : NO_VALUE,
    cost: formatEstimatedUsd(row.costUsdEstimated),
    unpriced: isUnpriced(row),
  }
}

export function dailyRow(row: DailyUsage, integer: Intl.NumberFormat) {
  return {
    date: row.date,
    turns: integer.format(row.turns),
    input: integer.format(row.inputTokens),
    cacheRead: integer.format(row.cachedInputTokens),
    cacheWrite: integer.format(row.cacheWriteTokens),
    output: integer.format(row.outputTokens),
    thought: integer.format(row.thoughtTokens),
    total: integer.format(row.totalTokens),
    duration: formatDurationMs(row.durationMs),
    cost: formatEstimatedUsd(row.costUsdEstimated),
    unpriced: isUnpriced(row),
  }
}

export function taskRow(task: EnrichedTask, integer: Intl.NumberFormat, t: Translate) {
  return {
    cardId: task.cardId,
    code: task.code,
    title: task.displayTitle,
    project: task.project,
    effortLevel: task.effort.level,
    effortLabel: task.effort.label,
    effortEstimated: task.effortEstimated,
    effortBadgeClass: task.effort.badgeClass,
    turns: integer.format(task.turns),
    duration: formatDurationMs(task.durationMs),
    humanDuration: formatDurationMs(task.humanDurationMs),
    speedup: formatSpeedup(task.speedup),
    tokens: formatTokenCount(task.totalTokens),
    tokensDetail: t('usage.analytics.inOutShort', {
      input: formatTokenCount(task.inputTokens),
      output: formatTokenCount(task.outputTokens + task.thoughtTokens),
    }),
    rate: formatTokensPerSec(task.tokensPerSec),
    cost: formatEstimatedUsd(task.costUsdEstimated),
    unpriced: isUnpriced(task),
  }
}
