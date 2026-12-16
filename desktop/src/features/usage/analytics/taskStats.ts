import { effortMetaFor, estimateEffortFromUsage, FIBONACCI_EFFORT_META, type EffortMeta } from '../../backlog/effort'
import { formatTokenCount } from '../../team/messageUsageFormat'
import type { TaskBreakdown } from '../usageAnalyticsApi'
import { formatDurationMs, formatEstimatedUsd } from '../useUsageAnalytics'
import { formatTokensPerSec, speedupOf } from './analyticsFormat'

export type TaskChartMode = 'effort' | 'tasks'
export type TaskChartMetric = 'tokens' | 'duration' | 'human_vs_ai'

const TOP_TASKS = 12
const SAMPLE_TITLES = 3
// Alturas e larguras mínimas: um grupo ou card com uso pequeno continua visível no gráfico.
const MIN_BUCKET_PERCENT = 6
const MIN_AI_BUCKET_PERCENT = 4
const MIN_BAR_PERCENT = 4
const MIN_AI_BAR_PERCENT = 3

export interface EnrichedTask extends Omit<TaskBreakdown, 'effort'> {
  code: string
  displayTitle: string
  project: string | null
  effort: EffortMeta
  effortEstimated: boolean
  humanDurationMs: number
  speedup: number | null
}

export interface EffortBucket {
  meta: EffortMeta
  count: number
  totalTokens: number
  totalDurationMs: number
  totalHumanDurationMs: number
  speedup: number | null
  totalTurns: number
  totalCostUsd: number | null
  heightPercent: number
  humanHeightPercent: number
  aiHeightPercent: number
  sampleTitles: string[]
}

export interface TaskBar {
  task: EnrichedTask
  cost: string
  rate: string
  metricFormatted: string
  widthPercent: number
  humanWidthPercent: number
  aiWidthPercent: number
}

// Sem esforço definido no card, ele é estimado pelo uso real para entrar na comparação humano × IA.
export function enrichTasks(rows: readonly TaskBreakdown[], projectName: (id: number | null) => string | null): EnrichedTask[] {
  return rows.map((row) => {
    const explicit = effortMetaFor(row.effort)
    const effort = explicit ?? estimateEffortFromUsage(row.totalTokens, row.durationMs, row.turns)
    return {
      ...row,
      code: row.publicId ?? row.cardId,
      displayTitle: row.title ?? row.cardId,
      project: projectName(row.projectId),
      effort,
      effortEstimated: explicit === null,
      humanDurationMs: effort.humanDurationMs,
      speedup: row.durationMs > 0 ? effort.humanDurationMs / row.durationMs : null,
    }
  })
}

function metricValueOf(metric: TaskChartMetric, tokens: number, aiMs: number, humanMs: number): number {
  if (metric === 'tokens') return tokens
  return metric === 'duration' ? aiMs : humanMs
}

function sum<T>(items: readonly T[], value: (item: T) => number): number {
  return items.reduce((acc, item) => acc + value(item), 0)
}

function percentOf(value: number, max: number, min: number): number {
  return Math.max((value / max) * 100, min)
}

function summarizeBucket(meta: EffortMeta, group: readonly EnrichedTask[], metric: TaskChartMetric) {
  const totalTokens = sum(group, (task) => task.totalTokens)
  const totalDurationMs = sum(group, (task) => task.durationMs)
  const totalHumanDurationMs = sum(group, (task) => task.humanDurationMs)
  const priced = group.filter((task) => task.costUsdEstimated !== null)
  return {
    meta,
    count: group.length,
    totalTokens,
    totalDurationMs,
    totalHumanDurationMs,
    speedup: speedupOf(totalHumanDurationMs, totalDurationMs),
    totalTurns: sum(group, (task) => task.turns),
    totalCostUsd: priced.length > 0 ? sum(priced, (task) => task.costUsdEstimated ?? 0) : null,
    metricValue: metricValueOf(metric, totalTokens, totalDurationMs, totalHumanDurationMs),
    sampleTitles: group.slice(0, SAMPLE_TITLES).map((task) => `${task.code} ${task.displayTitle}`),
  }
}

export function buildEffortBuckets(tasks: readonly EnrichedTask[], metric: TaskChartMetric): EffortBucket[] {
  if (tasks.length === 0) return []
  const raw = FIBONACCI_EFFORT_META.map((meta) =>
    summarizeBucket(meta, tasks.filter((task) => task.effort.level === meta.level), metric),
  )
  const maxValue = Math.max(1, ...raw.map((bucket) => bucket.metricValue))
  const maxComparisonMs = Math.max(1, ...raw.flatMap((bucket) => [bucket.totalHumanDurationMs, bucket.totalDurationMs]))
  return raw.map(({ metricValue, ...bucket }) => ({
    ...bucket,
    heightPercent: bucket.count > 0 ? percentOf(metricValue, maxValue, MIN_BUCKET_PERCENT) : 0,
    humanHeightPercent: bucket.count > 0 ? percentOf(bucket.totalHumanDurationMs, maxComparisonMs, MIN_BUCKET_PERCENT) : 0,
    aiHeightPercent:
      bucket.count > 0 && bucket.totalDurationMs > 0
        ? percentOf(bucket.totalDurationMs, maxComparisonMs, MIN_AI_BUCKET_PERCENT)
        : 0,
  }))
}

function taskMetric(task: EnrichedTask, metric: TaskChartMetric): number {
  return metricValueOf(metric, task.totalTokens, task.durationMs, task.humanDurationMs)
}

function formatTaskMetric(task: EnrichedTask, metric: TaskChartMetric): string {
  if (metric === 'tokens') return formatTokenCount(task.totalTokens)
  if (metric === 'duration') return formatDurationMs(task.durationMs)
  return `${formatDurationMs(task.humanDurationMs)} → ${formatDurationMs(task.durationMs)}`
}

export function buildTaskBars(tasks: readonly EnrichedTask[], metric: TaskChartMetric): TaskBar[] {
  const top = [...tasks].sort((a, b) => taskMetric(b, metric) - taskMetric(a, metric)).slice(0, TOP_TASKS)
  const maxValue = Math.max(1, ...top.map((task) => taskMetric(task, metric)))
  const maxComparisonMs = Math.max(1, ...top.flatMap((task) => [task.humanDurationMs, task.durationMs]))
  return top.map((task) => ({
    task,
    cost: formatEstimatedUsd(task.costUsdEstimated),
    rate: formatTokensPerSec(task.tokensPerSec),
    metricFormatted: formatTaskMetric(task, metric),
    widthPercent: percentOf(taskMetric(task, metric), maxValue, MIN_BAR_PERCENT),
    humanWidthPercent: percentOf(task.humanDurationMs, maxComparisonMs, MIN_BAR_PERCENT),
    aiWidthPercent: task.durationMs > 0 ? percentOf(task.durationMs, maxComparisonMs, MIN_AI_BAR_PERCENT) : 0,
  }))
}

export function summarizeTasks(tasks: readonly EnrichedTask[]) {
  const totalDurationMs = sum(tasks, (task) => task.durationMs)
  const totalHumanDurationMs = sum(tasks, (task) => task.humanDurationMs)
  const totalTokens = sum(tasks, (task) => task.totalTokens)
  return {
    count: tasks.length,
    totalDuration: formatDurationMs(totalDurationMs),
    totalHumanDuration: formatDurationMs(totalHumanDurationMs),
    speedup: speedupOf(totalHumanDurationMs, totalDurationMs),
    avgRate: formatTokensPerSec(totalDurationMs > 0 ? totalTokens / (totalDurationMs / 1000) : null),
  }
}
