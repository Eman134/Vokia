import { formatTokenCount } from '../../team/messageUsageFormat'
import type { UsageAnalyticsResponse } from '../usageAnalyticsApi'
import { formatEstimatedUsd } from '../useUsageAnalytics'
import { shortDateLabel } from './analyticsFormat'

export type ChartMetric = 'tokens' | 'cost'

const PROVIDER_BAR_CLASSES: Record<string, string> = {
  claude: 'bg-feature-orange',
  codex: 'bg-feature-green',
  opencode: 'bg-feature-blue',
  antigravity: 'bg-feature-purple',
  gemini: 'bg-feature-purple',
}
const FALLBACK_BAR_PALETTE = ['bg-project-teal', 'bg-project-rose', 'bg-project-yellow', 'bg-accent', 'bg-project-pink'] as const
// Segmento mínimo visível para um provedor com uso pequeno não sumir da pilha.
const MIN_SEGMENT_PERCENT = 3

export interface StackedBarSegment {
  providerId: string
  label: string
  formattedValue: string
  heightPercent: number
  colorClass: string
}

export interface StackedBarDay {
  date: string
  shortLabel: string
  totalFormatted: string
  segments: StackedBarSegment[]
}

export interface StackedDaysInput {
  response: UsageAnalyticsResponse
  metric: ChartMetric
  providerOrder: readonly string[]
  providerLabel: (id: string) => string
  locale: string
  unpricedLabel: string
}

export function providerBarClass(id: string, index: number): string {
  return PROVIDER_BAR_CLASSES[id.toLowerCase()] ?? FALLBACK_BAR_PALETTE[index % FALLBACK_BAR_PALETTE.length]!
}

export function providerOrderOf(response: UsageAnalyticsResponse | null): string[] {
  const fromBreakdown = response?.byProvider.map((entry) => entry.providerId) ?? []
  if (fromBreakdown.length > 0) return fromBreakdown
  return [...new Set((response?.dailyByProvider ?? []).map((entry) => entry.providerId))]
}

function valuesByDayAndProvider(response: UsageAnalyticsResponse, metric: ChartMetric): Map<string, Map<string, number>> {
  const result = new Map<string, Map<string, number>>()
  for (const entry of response.dailyByProvider) {
    const inner = result.get(entry.date) ?? new Map<string, number>()
    inner.set(entry.providerId, metric === 'tokens' ? entry.totalTokens : (entry.costUsdEstimated ?? 0))
    result.set(entry.date, inner)
  }
  return result
}

export function buildStackedDays(input: StackedDaysInput): StackedBarDay[] {
  const { response, metric } = input
  if (response.daily.length === 0) return []
  const values = valuesByDayAndProvider(response, metric)
  const format = (value: number) => (metric === 'tokens' ? formatTokenCount(value) : formatEstimatedUsd(value))
  const days = response.daily.map((day) => {
    const segments = input.providerOrder
      .map((providerId, index) => ({ providerId, index, value: values.get(day.date)?.get(providerId) ?? 0 }))
      .filter((segment) => segment.value > 0)
    return { date: day.date, segments, total: segments.reduce((sum, segment) => sum + segment.value, 0) }
  })
  const maxTotal = Math.max(0, ...days.map((day) => day.total))
  return days.map((day) => ({
    date: day.date,
    shortLabel: shortDateLabel(day.date, input.locale),
    totalFormatted: metric === 'cost' && day.total <= 0 ? input.unpricedLabel : format(day.total),
    segments: day.segments.map((segment) => ({
      providerId: segment.providerId,
      label: input.providerLabel(segment.providerId),
      formattedValue: format(segment.value),
      heightPercent: maxTotal > 0 ? Math.max((segment.value / maxTotal) * 100, MIN_SEGMENT_PERCENT) : 0,
      colorClass: providerBarClass(segment.providerId, segment.index),
    })),
  }))
}
