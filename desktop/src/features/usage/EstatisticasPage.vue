<script setup lang="ts">
import { computed, onMounted, ref } from 'vue'
import { storeToRefs } from 'pinia'
import { useI18n } from 'vue-i18n'
import { PAGE_INSET_CLASSES } from '../../ui/pageLayout'
import { INK_FOCUS_CLASSES } from '../../ui/handDrawn'
import UiBadge from '../../ui/UiBadge.vue'
import UiButton from '../../ui/UiButton.vue'
import UiEmpty from '../../ui/UiEmpty.vue'
import UiNotice from '../../ui/UiNotice.vue'
import UiPageHeader from '../../ui/UiPageHeader.vue'
import UiSegmented from '../../ui/UiSegmented.vue'
import UiSkeleton from '../../ui/UiSkeleton.vue'
import UiSelect from '../../ui/UiSelect.vue'
import UiTable from '../../ui/UiTable.vue'
import { useProjects } from '../projects/useProjects'
import { useProviders } from '../providers/useProviders'
import AgentPortrait from '../team/AgentPortrait.vue'
import {
  FIBONACCI_EFFORT_META,
  effortMetaFor,
  estimateEffortFromUsage,
  type EffortMeta,
  type FibonacciEffort,
} from '../backlog/effort'
import { useRoster } from '../team/useRoster'
import { formatTokenCount } from '../team/messageUsageFormat'
import {
  PERIOD_OPTIONS,
  formatDurationMs,
  formatEstimatedUsd,
  useUsageAnalytics,
  type PeriodPreset,
} from './useUsageAnalytics'

type ChartMetric = 'tokens' | 'cost'

const { t, locale } = useI18n()

const PAGE_TITLE = computed(() => t('usage.analytics.pageTitle'))
const PAGE_SUBTITLE = computed(() => t('usage.analytics.pageSubtitle'))
const COST_BADGE_LABEL = computed(() => t('usage.analytics.costBadge'))
const COST_DISCLAIMER_DEFAULT = computed(() => t('usage.analytics.costDisclaimerDefault'))
const EMPTY_TITLE = computed(() => t('usage.analytics.emptyTitle'))
const EMPTY_TEXT = computed(() => t('usage.analytics.emptyText'))
const UNPRICED_COST_LABEL = computed(() => t('usage.analytics.unpriced'))
const ALL_VALUE = '__all__'

const PAGE_CLASSES = `min-w-0 flex-1 overflow-y-auto ${PAGE_INSET_CLASSES}`
const CARD_CLASSES = 'flex min-w-0 flex-col gap-1.5 rounded-md border border-line bg-surface p-4'
const SECTION_CARD_CLASSES = 'flex min-w-0 flex-col gap-3 rounded-md border border-line bg-surface p-4'
const DATE_INPUT_CLASSES = `h-9 rounded-md border border-line bg-surface px-2.5 text-control text-ink transition-colors hover:border-faint ${INK_FOCUS_CLASSES}`

const CHART_METRIC_OPTIONS = computed((): readonly { label: string; value: ChartMetric }[] => [
  { label: t('usage.analytics.metricTokens'), value: 'tokens' },
  { label: t('usage.analytics.metricCost'), value: 'cost' },
])

const PROVIDER_BAR_CLASSES: Record<string, string> = {
  claude: 'bg-feature-orange',
  codex: 'bg-feature-green',
  opencode: 'bg-feature-blue',
  antigravity: 'bg-feature-purple',
  gemini: 'bg-feature-purple',
}

const FALLBACK_BAR_PALETTE = [
  'bg-project-teal',
  'bg-project-rose',
  'bg-project-yellow',
  'bg-accent',
  'bg-project-pink',
] as const

const PIE_COLORS = [
  '#3b82f6',
  '#10b981',
  '#f59e0b',
  '#8b5cf6',
  '#ec4899',
  '#06b6d4',
  '#ef4444',
  '#84cc16',
] as const

const showDetailedTables = ref(false)

const PIE_RADIUS = 72
const PIE_CIRCUMFERENCE = 2 * Math.PI * PIE_RADIUS

const INT_FORMAT = computed(() => new Intl.NumberFormat(locale.value))

const AGENT_COLUMNS = computed(() => [
  { key: 'agent', title: t('usage.analytics.colAgent') },
  { key: 'turns', title: t('usage.analytics.colTurns'), align: 'right' as const },
  { key: 'input', title: t('usage.analytics.colInput'), align: 'right' as const },
  { key: 'cache', title: t('usage.analytics.colCache'), align: 'right' as const },
  { key: 'output', title: t('usage.analytics.colOutputThought'), align: 'right' as const },
  { key: 'cost', title: t('usage.analytics.colCost'), align: 'right' as const },
])

const MODEL_COLUMNS = computed(() => [
  { key: 'model', title: t('usage.analytics.colModel') },
  { key: 'turns', title: t('usage.analytics.colTurns'), align: 'right' as const },
  { key: 'tokens', title: t('usage.analytics.colTokens'), align: 'right' as const },
  { key: 'thought', title: t('usage.analytics.colThought'), align: 'right' as const },
  { key: 'cost', title: t('usage.analytics.colCost'), align: 'right' as const },
])

const DAILY_COLUMNS = computed(() => [
  { key: 'date', title: t('usage.analytics.colDate') },
  { key: 'turns', title: t('usage.analytics.colTurns'), align: 'right' as const },
  { key: 'input', title: t('usage.analytics.colInput'), align: 'right' as const },
  { key: 'cacheRead', title: t('usage.analytics.colCacheRead'), align: 'right' as const },
  { key: 'cacheWrite', title: t('usage.analytics.colCacheWrite'), align: 'right' as const },
  { key: 'output', title: t('usage.analytics.colOutput'), align: 'right' as const },
  { key: 'thought', title: t('usage.analytics.colThought'), align: 'right' as const },
  { key: 'total', title: t('usage.analytics.colTotalTokens'), align: 'right' as const },
  { key: 'duration', title: t('usage.analytics.colDuration'), align: 'right' as const },
  { key: 'cost', title: t('usage.analytics.colCostEst'), align: 'right' as const },
])

const TASK_COLUMNS = computed(() => [
  { key: 'task', title: t('usage.analytics.colTask') },
  { key: 'effort', title: t('usage.analytics.colEffort') },
  { key: 'turns', title: t('usage.analytics.colTurns'), align: 'right' as const },
  { key: 'duration', title: t('usage.analytics.colAiTime'), align: 'right' as const },
  { key: 'comparison', title: t('usage.analytics.metricHumanVsAi'), align: 'right' as const },
  { key: 'tokens', title: t('usage.analytics.colTokens'), align: 'right' as const },
  { key: 'rate', title: t('usage.analytics.colRate'), align: 'right' as const },
  { key: 'cost', title: t('usage.analytics.colCost'), align: 'right' as const },
])

type TaskChartMode = 'effort' | 'tasks'
type TaskChartMetric = 'tokens' | 'duration' | 'human_vs_ai'

const TASK_CHART_MODE_OPTIONS = computed((): { label: string; value: TaskChartMode }[] => [
  { label: t('usage.analytics.modeEffort'), value: 'effort' },
  { label: t('usage.analytics.modeByTask'), value: 'tasks' },
])

const TASK_CHART_METRIC_OPTIONS = computed((): { label: string; value: TaskChartMetric }[] => [
  { label: t('usage.analytics.metricHumanVsAi'), value: 'human_vs_ai' },
  { label: t('usage.analytics.metricTokens'), value: 'tokens' },
  { label: t('usage.analytics.metricAiTime'), value: 'duration' },
])

const analytics = useUsageAnalytics()
const projectsStore = useProjects()
const roster = useRoster()
const providersStore = useProviders()
const { data, loading, error, isEmpty, period, customFrom, customTo } = storeToRefs(analytics)

const chartMetric = ref<ChartMetric>('tokens')
const draftFrom = ref(customFrom.value)
const draftTo = ref(customTo.value)

const periodModel = computed<PeriodPreset>({
  get: () => period.value,
  set: (value) => {
    if (value === 'custom') {
      draftFrom.value = customFrom.value
      draftTo.value = customTo.value
    }
    void analytics.setPeriod(value)
  },
})

const projectOptions = computed(() => [
  { label: t('usage.analytics.allProjects'), value: ALL_VALUE },
  ...projectsStore.projects.map((p) => ({ label: p.name, value: String(p.id) })),
])

const projectModel = computed<string>({
  get: () => (analytics.projectId === null ? ALL_VALUE : String(analytics.projectId)),
  set: (value) => {
    void analytics.setProjectFilter(value === ALL_VALUE ? null : Number(value))
  },
})

const agentOptions = computed(() => {
  const seen = new Map<string, string>()
  for (const agent of roster.agents) {
    seen.set(agent.id, agent.name)
  }
  for (const row of data.value?.byAgent ?? []) {
    if (!seen.has(row.agentId)) {
      seen.set(row.agentId, roster.nameOf(row.agentId))
    }
  }
  return [
    { label: t('usage.analytics.allAgents'), value: ALL_VALUE },
    ...Array.from(seen.entries()).map(([value, label]) => ({ label, value })),
  ]
})

const agentModel = computed<string>({
  get: () => analytics.agentId ?? ALL_VALUE,
  set: (value) => {
    void analytics.setAgentFilter(value === ALL_VALUE ? null : value)
  },
})

const providerOptions = computed(() => {
  const seen = new Map<string, string>()
  for (const provider of providersStore.providers) {
    seen.set(provider.id, provider.label)
  }
  for (const row of data.value?.byProvider ?? []) {
    if (!seen.has(row.providerId)) {
      seen.set(row.providerId, row.providerId)
    }
  }
  return [
    { label: t('usage.analytics.allProviders'), value: ALL_VALUE },
    ...Array.from(seen.entries()).map(([value, label]) => ({ label, value })),
  ]
})

const providerModel = computed<string>({
  get: () => analytics.providerId ?? ALL_VALUE,
  set: (value) => {
    void analytics.setProviderFilter(value === ALL_VALUE ? null : value)
  },
})

function providerLabel(id: string): string {
  return providersStore.providers.find((p) => p.id === id)?.label ?? id
}

function providerBarClass(id: string, index: number): string {
  const known = PROVIDER_BAR_CLASSES[id.toLowerCase()]
  if (known) return known
  return FALLBACK_BAR_PALETTE[index % FALLBACK_BAR_PALETTE.length]
}

const providerOrder = computed<string[]>(() => {
  const fromBreakdown = data.value?.byProvider.map((p) => p.providerId) ?? []
  if (fromBreakdown.length > 0) return fromBreakdown
  const set = new Set<string>()
  for (const entry of data.value?.dailyByProvider ?? []) {
    set.add(entry.providerId)
  }
  return Array.from(set)
})

interface StackedBarSegment {
  providerId: string
  label: string
  value: number
  formattedValue: string
  heightPercent: number
  colorClass: string
}

interface StackedBarDay {
  date: string
  shortLabel: string
  totalValue: number
  totalFormatted: string
  segments: StackedBarSegment[]
}

function shortDateLabel(isoDate: string): string {
  const [, month, day] = isoDate.split('-')
  return month && day ? `${day}/${month}` : isoDate
}

const stackedDays = computed<StackedBarDay[]>(() => {
  const response = data.value
  if (!response || response.daily.length === 0) return []
  const byDayProvider = new Map<string, Map<string, { tokens: number; cost: number | null }>>()
  for (const entry of response.dailyByProvider) {
    let inner = byDayProvider.get(entry.date)
    if (!inner) {
      inner = new Map()
      byDayProvider.set(entry.date, inner)
    }
    inner.set(entry.providerId, {
      tokens: entry.totalTokens,
      cost: entry.costUsdEstimated,
    })
  }
  const metric = chartMetric.value
  const rawDays = response.daily.map((day) => {
    const providerMap = byDayProvider.get(day.date)
    const segmentsRaw = providerOrder.value
      .map((providerId, index) => {
        const entry = providerMap?.get(providerId)
        const value = metric === 'tokens' ? (entry?.tokens ?? 0) : (entry?.cost ?? 0)
        return {
          providerId,
          label: providerLabel(providerId),
          value,
          colorClass: providerBarClass(providerId, index),
        }
      })
      .filter((seg) => seg.value > 0)
    const totalValue = segmentsRaw.reduce((acc, seg) => acc + seg.value, 0)
    return { date: day.date, totalValue, segmentsRaw }
  })
  const maxTotal = rawDays.reduce((max, item) => Math.max(max, item.totalValue), 0)
  return rawDays.map((item) => {
    const segments: StackedBarSegment[] = item.segmentsRaw.map((seg) => ({
      providerId: seg.providerId,
      label: seg.label,
      value: seg.value,
      formattedValue:
        metric === 'tokens' ? formatTokenCount(seg.value) : formatEstimatedUsd(seg.value),
      heightPercent: maxTotal > 0 ? Math.max((seg.value / maxTotal) * 100, 3) : 0,
      colorClass: seg.colorClass,
    }))
    const totalFormatted =
      metric === 'tokens'
        ? formatTokenCount(item.totalValue)
        : item.totalValue > 0
          ? formatEstimatedUsd(item.totalValue)
          : UNPRICED_COST_LABEL.value
    return {
      date: item.date,
      shortLabel: shortDateLabel(item.date),
      totalValue: item.totalValue,
      totalFormatted,
      segments,
    }
  })
})

const agentRows = computed(() =>
  (data.value?.byAgent ?? []).map((row) => ({
    agentId: row.agentId,
    agent: roster.nameOf(row.agentId),
    turns: INT_FORMAT.value.format(row.turns),
    input: formatTokenCount(row.inputTokens),
    cache: formatTokenCount(row.cachedInputTokens + row.cacheWriteTokens),
    output:
      row.thoughtTokens > 0
        ? `${formatTokenCount(row.outputTokens)} (+${formatTokenCount(row.thoughtTokens)})`
        : formatTokenCount(row.outputTokens),
    cost: formatEstimatedUsd(row.costUsdEstimated),
    unpriced: row.unpricedTurns > 0 && row.costUsdEstimated === null,
  })),
)

interface AgentPieSlice {
  agentId: string
  name: string
  tokens: number
  percent: number
  color: string
  dashArray: string
  dashOffset: number
}

const agentPieSlices = computed<AgentPieSlice[]>(() => {
  const rows = (data.value?.byAgent ?? []).filter((r) => r.totalTokens > 0)
  const total = rows.reduce((sum, r) => sum + r.totalTokens, 0)
  if (total <= 0) return []
  let offset = 0
  return rows.map((row, index) => {
    const ratio = row.totalTokens / total
    const length = ratio * PIE_CIRCUMFERENCE
    const slice: AgentPieSlice = {
      agentId: row.agentId,
      name: roster.nameOf(row.agentId),
      tokens: row.totalTokens,
      percent: ratio * 100,
      color: PIE_COLORS[index % PIE_COLORS.length],
      dashArray: `${length} ${PIE_CIRCUMFERENCE}`,
      dashOffset: -offset,
    }
    offset += length
    return slice
  })
})

interface FloatingTooltipPos {
  x: number
  y: number
  wrapperWidth: number
  placeBelow: boolean
}

function anchorTooltipToElement(
  wrapper: HTMLElement | null,
  target: Element | null,
  topThreshold = 44,
): FloatingTooltipPos | null {
  if (!wrapper || !target) return null
  const wrapperRect = wrapper.getBoundingClientRect()
  const targetRect = target.getBoundingClientRect()
  const x = targetRect.left - wrapperRect.left + targetRect.width / 2
  const y = targetRect.top - wrapperRect.top + targetRect.height / 2
  return { x, y, wrapperWidth: wrapperRect.width, placeBelow: y < topThreshold }
}

function anchorTooltipToPoint(
  wrapper: HTMLElement | null,
  clientX: number,
  clientY: number,
  topThreshold = 44,
): FloatingTooltipPos | null {
  if (!wrapper) return null
  const wrapperRect = wrapper.getBoundingClientRect()
  const x = clientX - wrapperRect.left
  const y = clientY - wrapperRect.top
  return { x, y, wrapperWidth: wrapperRect.width, placeBelow: y < topThreshold }
}

function tooltipStyleFor(
  pos: FloatingTooltipPos | null,
  edgeMargin = 140,
  offsetY = 12,
): Record<string, string> {
  if (!pos) return {}
  const top = `${pos.y}px`
  const translateY = pos.placeBelow ? `${offsetY}px` : `calc(-100% - ${offsetY}px)`
  if (pos.x < edgeMargin) {
    return {
      left: `${Math.max(0, pos.x - 12)}px`,
      top,
      transform: `translate(0, ${translateY})`,
    }
  }
  if (pos.wrapperWidth - pos.x < edgeMargin) {
    return {
      right: `${Math.max(0, pos.wrapperWidth - pos.x - 12)}px`,
      top,
      transform: `translate(0, ${translateY})`,
    }
  }
  return {
    left: `${pos.x}px`,
    top,
    transform: `translate(-50%, ${translateY})`,
  }
}

const stackedChartWrapperRef = ref<HTMLElement | null>(null)
const hoveredStackedDay = ref<StackedBarDay | null>(null)
const hoveredStackedPos = ref<FloatingTooltipPos | null>(null)

function onStackedDayMove(day: StackedBarDay, event: MouseEvent) {
  hoveredStackedDay.value = day
  hoveredStackedPos.value = anchorTooltipToPoint(
    stackedChartWrapperRef.value,
    event.clientX,
    event.clientY,
    56,
  )
}

function onStackedDayLeave() {
  hoveredStackedDay.value = null
  hoveredStackedPos.value = null
}

const hoveredStackedTooltipStyle = computed(() =>
  tooltipStyleFor(hoveredStackedPos.value, 110, 10),
)

const hoveredPieAgent = ref<string | null>(null)
const pieChartWrapperRef = ref<HTMLElement | null>(null)
const hoveredPiePos = ref<FloatingTooltipPos | null>(null)

const hoveredPieSlice = computed(() =>
  hoveredPieAgent.value
    ? agentPieSlices.value.find((s) => s.agentId === hoveredPieAgent.value) ?? null
    : null,
)

function onPieSliceMove(slice: AgentPieSlice, event: MouseEvent) {
  hoveredPieAgent.value = slice.agentId
  hoveredPiePos.value = anchorTooltipToPoint(
    pieChartWrapperRef.value,
    event.clientX,
    event.clientY,
    40,
  )
}

function onPieSliceLeave() {
  hoveredPieAgent.value = null
  hoveredPiePos.value = null
}

const hoveredPieTooltipStyle = computed(() =>
  tooltipStyleFor(hoveredPiePos.value, 90, 10),
)

const modelRows = computed(() =>
  (data.value?.byModel ?? []).map((row) => ({
    model: row.model,
    provider: providerLabel(row.providerId),
    turns: INT_FORMAT.value.format(row.turns),
    tokens: formatTokenCount(row.totalTokens),
    thought: row.thoughtTokens > 0 ? formatTokenCount(row.thoughtTokens) : '—',
    cost: formatEstimatedUsd(row.costUsdEstimated),
    unpriced: row.unpricedTurns > 0 && row.costUsdEstimated === null,
    priceBasis: row.priceBasis,
  })),
)

const dailyRows = computed(() =>
  [...(data.value?.daily ?? [])].reverse().map((row) => ({
    date: row.date,
    turns: INT_FORMAT.value.format(row.turns),
    input: INT_FORMAT.value.format(row.inputTokens),
    cacheRead: INT_FORMAT.value.format(row.cachedInputTokens),
    cacheWrite: INT_FORMAT.value.format(row.cacheWriteTokens),
    output: INT_FORMAT.value.format(row.outputTokens),
    thought: INT_FORMAT.value.format(row.thoughtTokens),
    total: INT_FORMAT.value.format(row.totalTokens),
    duration: formatDurationMs(row.durationMs),
    cost: formatEstimatedUsd(row.costUsdEstimated),
    unpriced: row.unpricedTurns > 0 && row.costUsdEstimated === null,
  })),
)

const hoveredLineIndex = ref<number | null>(null)
const lineChartWrapperRef = ref<HTMLElement | null>(null)
const hoveredLinePos = ref<FloatingTooltipPos | null>(null)

function onLinePointEnter(index: number, event: MouseEvent) {
  hoveredLineIndex.value = index
  hoveredLinePos.value = anchorTooltipToElement(
    lineChartWrapperRef.value,
    event.currentTarget as SVGCircleElement | null,
  )
}

function onLinePointLeave() {
  hoveredLineIndex.value = null
  hoveredLinePos.value = null
}

const hoveredLineTooltipStyle = computed(() =>
  tooltipStyleFor(hoveredLinePos.value, 180, 12),
)

const LINE_CHART_W = 680
const LINE_CHART_H = 190
const LINE_PAD_L = 48
const LINE_PAD_R = 16
const LINE_PAD_T = 16
const LINE_PAD_B = 28

const tokenLineChart = computed(() => {
  const days = data.value?.daily ?? []
  if (days.length === 0) return null
  const plotW = LINE_CHART_W - LINE_PAD_L - LINE_PAD_R
  const plotH = LINE_CHART_H - LINE_PAD_T - LINE_PAD_B
  const maxTokens = Math.max(1, ...days.map((d) => d.totalTokens))
  const count = days.length
  const xFor = (i: number) =>
    count === 1 ? LINE_PAD_L + plotW / 2 : LINE_PAD_L + (i / (count - 1)) * plotW
  const yFor = (val: number) => LINE_PAD_T + plotH - (val / maxTokens) * plotH

  const points = days.map((day, i) => {
    const outputTotal = day.outputTokens + day.thoughtTokens
    return {
      index: i,
      date: day.date,
      shortLabel: shortDateLabel(day.date),
      x: xFor(i),
      yTotal: yFor(day.totalTokens),
      yOutput: yFor(outputTotal),
      totalTokens: day.totalTokens,
      inputTokens: day.inputTokens,
      outputTotal,
      turns: day.turns,
      duration: formatDurationMs(day.durationMs),
      cost: formatEstimatedUsd(day.costUsdEstimated),
    }
  })

  const totalLine = points.map((p) => `${p.x.toFixed(1)},${p.yTotal.toFixed(1)}`).join(' ')
  const outputLine = points.map((p) => `${p.x.toFixed(1)},${p.yOutput.toFixed(1)}`).join(' ')
  const baseY = (LINE_PAD_T + plotH).toFixed(1)
  const firstX = points[0].x.toFixed(1)
  const lastX = points[points.length - 1].x.toFixed(1)
  const areaPath = `M ${firstX} ${baseY} L ${points.map((p) => `${p.x.toFixed(1)} ${p.yTotal.toFixed(1)}`).join(' L ')} L ${lastX} ${baseY} Z`

  const yTicks = [0, 0.5, 1].map((ratio) => ({
    y: yFor(maxTokens * ratio),
    label: formatTokenCount(Math.round(maxTokens * ratio)),
  }))

  const xLabelStep = Math.max(1, Math.ceil(points.length / 8))
  return { points, totalLine, outputLine, areaPath, yTicks, xLabelStep, plotBottom: LINE_PAD_T + plotH }
})

function formatTokensPerSec(rate: number | null): string {
  if (rate === null || !Number.isFinite(rate) || rate <= 0) return '—'
  if (rate >= 1000) return `${(rate / 1000).toFixed(1)}k tok/s`
  return `${rate.toFixed(1)} tok/s`
}

function projectNameOf(projectId: number | null): string | null {
  if (projectId === null) return null
  return projectsStore.projects.find((p) => p.id === projectId)?.name ?? null
}

function formatSpeedup(ratio: number | null): string {
  if (ratio === null || !Number.isFinite(ratio) || ratio <= 0) return '—'
  if (ratio >= 100) return `${Math.round(ratio)}x`
  if (ratio >= 10) return `${ratio.toFixed(1)}x`
  return `${ratio.toFixed(2)}x`
}

const taskChartMode = ref<TaskChartMode>('effort')
const taskChartMetric = ref<TaskChartMetric>('human_vs_ai')
const selectedEffortFilter = ref<FibonacciEffort | null>(null)

const enrichedTasks = computed(() =>
  (data.value?.byTask ?? []).map((row) => {
    const explicit = effortMetaFor(row.effort)
    const effort = explicit ?? estimateEffortFromUsage(row.totalTokens, row.durationMs, row.turns)
    const effortEstimated = explicit === null
    const humanDurationMs = effort.humanDurationMs
    const speedup = row.durationMs > 0 ? humanDurationMs / row.durationMs : null
    return {
      ...row,
      code: row.publicId ?? row.cardId,
      displayTitle: row.title ?? row.cardId,
      project: projectNameOf(row.projectId),
      effort,
      effortEstimated,
      humanDurationMs,
      speedup,
    }
  }),
)

const taskRows = computed(() => {
  const list = selectedEffortFilter.value
    ? enrichedTasks.value.filter((row) => row.effort.level === selectedEffortFilter.value)
    : enrichedTasks.value
  return list.map((row) => ({
    cardId: row.cardId,
    code: row.code,
    title: row.displayTitle,
    project: row.project,
    effortLevel: row.effort.level,
    effortLabel: row.effort.label,
    effortEstimated: row.effortEstimated,
    effortBadgeClass: row.effort.badgeClass,
    turns: INT_FORMAT.value.format(row.turns),
    duration: formatDurationMs(row.durationMs),
    humanDuration: formatDurationMs(row.humanDurationMs),
    speedup: formatSpeedup(row.speedup),
    tokens: formatTokenCount(row.totalTokens),
    tokensDetail: t('usage.analytics.inOutShort', {
      input: formatTokenCount(row.inputTokens),
      output: formatTokenCount(row.outputTokens + row.thoughtTokens),
    }),
    rate: formatTokensPerSec(row.tokensPerSec),
    cost: formatEstimatedUsd(row.costUsdEstimated),
    unpriced: row.unpricedTurns > 0 && row.costUsdEstimated === null,
  }))
})

interface EffortBucketItem {
  meta: EffortMeta
  count: number
  totalTokens: number
  totalDurationMs: number
  totalHumanDurationMs: number
  speedup: number | null
  totalTurns: number
  totalCostUsd: number | null
  metricValue: number
  metricFormatted: string
  heightPercent: number
  humanHeightPercent: number
  aiHeightPercent: number
  sampleTitles: string[]
}

const taskEffortBuckets = computed<EffortBucketItem[]>(() => {
  const tasks = enrichedTasks.value
  if (tasks.length === 0) return []
  const metric = taskChartMetric.value
  const raw = FIBONACCI_EFFORT_META.map((meta) => {
    const group = tasks.filter((t) => t.effort.level === meta.level)
    const totalTokens = group.reduce((acc, t) => acc + t.totalTokens, 0)
    const totalDurationMs = group.reduce((acc, t) => acc + t.durationMs, 0)
    const totalHumanDurationMs = group.reduce((acc, t) => acc + t.humanDurationMs, 0)
    const speedup = totalDurationMs > 0 && totalHumanDurationMs > 0 ? totalHumanDurationMs / totalDurationMs : null
    const totalTurns = group.reduce((acc, t) => acc + t.turns, 0)
    const priced = group.filter((t) => t.costUsdEstimated !== null)
    const totalCostUsd =
      priced.length > 0 ? priced.reduce((acc, t) => acc + (t.costUsdEstimated ?? 0), 0) : null
    const metricValue =
      metric === 'tokens'
        ? totalTokens
        : metric === 'duration'
          ? totalDurationMs
          : totalHumanDurationMs
    return {
      meta,
      count: group.length,
      totalTokens,
      totalDurationMs,
      totalHumanDurationMs,
      speedup,
      totalTurns,
      totalCostUsd,
      metricValue,
      metricFormatted:
        metric === 'tokens'
          ? formatTokenCount(totalTokens)
          : metric === 'duration'
            ? formatDurationMs(totalDurationMs)
            : formatSpeedup(speedup),
      sampleTitles: group.slice(0, 3).map((t) => `${t.code} ${t.displayTitle}`),
    }
  })
  const maxVal = Math.max(1, ...raw.map((b) => b.metricValue))
  const maxComparisonMs = Math.max(
    1,
    ...raw.flatMap((b) => [b.totalHumanDurationMs, b.totalDurationMs]),
  )
  return raw.map((b) => ({
    ...b,
    heightPercent: b.count > 0 ? Math.max((b.metricValue / maxVal) * 100, 6) : 0,
    humanHeightPercent:
      b.count > 0 ? Math.max((b.totalHumanDurationMs / maxComparisonMs) * 100, 6) : 0,
    aiHeightPercent:
      b.count > 0 && b.totalDurationMs > 0
        ? Math.max((b.totalDurationMs / maxComparisonMs) * 100, 4)
        : 0,
  }))
})

interface TaskBarItem {
  cardId: string
  code: string
  title: string
  project: string | null
  effort: EffortMeta
  effortEstimated: boolean
  turns: number
  totalTokens: number
  durationMs: number
  humanDurationMs: number
  speedup: number | null
  cost: string
  rate: string
  metricValue: number
  metricFormatted: string
  widthPercent: number
  humanWidthPercent: number
  aiWidthPercent: number
}

const taskBarItems = computed<TaskBarItem[]>(() => {
  const tasks = enrichedTasks.value
  if (tasks.length === 0) return []
  const metric = taskChartMetric.value
  const sorted = [...tasks]
    .sort((a, b) =>
      metric === 'tokens'
        ? b.totalTokens - a.totalTokens
        : metric === 'duration'
          ? b.durationMs - a.durationMs
          : b.humanDurationMs - a.humanDurationMs,
    )
    .slice(0, 12)
  const maxVal = Math.max(
    1,
    ...sorted.map((t) =>
      metric === 'tokens'
        ? t.totalTokens
        : metric === 'duration'
          ? t.durationMs
          : t.humanDurationMs,
    ),
  )
  const maxComparisonMs = Math.max(
    1,
    ...sorted.flatMap((t) => [t.humanDurationMs, t.durationMs]),
  )
  return sorted.map((t) => {
    const metricValue =
      metric === 'tokens'
        ? t.totalTokens
        : metric === 'duration'
          ? t.durationMs
          : t.humanDurationMs
    return {
      cardId: t.cardId,
      code: t.code,
      title: t.displayTitle,
      project: t.project,
      effort: t.effort,
      effortEstimated: t.effortEstimated,
      turns: t.turns,
      totalTokens: t.totalTokens,
      durationMs: t.durationMs,
      humanDurationMs: t.humanDurationMs,
      speedup: t.speedup,
      cost: formatEstimatedUsd(t.costUsdEstimated),
      rate: formatTokensPerSec(t.tokensPerSec),
      metricValue,
      metricFormatted:
        metric === 'tokens'
          ? formatTokenCount(t.totalTokens)
          : metric === 'duration'
            ? formatDurationMs(t.durationMs)
            : `${formatDurationMs(t.humanDurationMs)} → ${formatDurationMs(t.durationMs)}`,
      widthPercent: Math.max((metricValue / maxVal) * 100, 4),
      humanWidthPercent: Math.max((t.humanDurationMs / maxComparisonMs) * 100, 4),
      aiWidthPercent: t.durationMs > 0 ? Math.max((t.durationMs / maxComparisonMs) * 100, 3) : 0,
    }
  })
})

const taskChartWrapperRef = ref<HTMLElement | null>(null)
const hoveredEffortBucket = ref<EffortBucketItem | null>(null)
const hoveredTaskBar = ref<TaskBarItem | null>(null)
const hoveredTaskChartPos = ref<FloatingTooltipPos | null>(null)

function onEffortBucketMove(bucket: EffortBucketItem, event: MouseEvent) {
  hoveredTaskBar.value = null
  hoveredEffortBucket.value = bucket
  hoveredTaskChartPos.value = anchorTooltipToPoint(
    taskChartWrapperRef.value,
    event.clientX,
    event.clientY,
    56,
  )
}

function onTaskBarMove(item: TaskBarItem, event: MouseEvent) {
  hoveredEffortBucket.value = null
  hoveredTaskBar.value = item
  hoveredTaskChartPos.value = anchorTooltipToPoint(
    taskChartWrapperRef.value,
    event.clientX,
    event.clientY,
    56,
  )
}

function onTaskChartLeave() {
  hoveredEffortBucket.value = null
  hoveredTaskBar.value = null
  hoveredTaskChartPos.value = null
}

const hoveredTaskChartTooltipStyle = computed(() =>
  tooltipStyleFor(hoveredTaskChartPos.value, 140, 10),
)

function toggleEffortFilter(level: FibonacciEffort) {
  selectedEffortFilter.value = selectedEffortFilter.value === level ? null : level
}

const taskSummary = computed(() => {
  const tasks = enrichedTasks.value
  const totalDurationMs = tasks.reduce((acc, row) => acc + row.durationMs, 0)
  const totalHumanDurationMs = tasks.reduce((acc, row) => acc + row.humanDurationMs, 0)
  const totalTokens = tasks.reduce((acc, row) => acc + row.totalTokens, 0)
  const avgRate = totalDurationMs > 0 ? (totalTokens / (totalDurationMs / 1000)) : null
  const speedup = totalDurationMs > 0 && totalHumanDurationMs > 0 ? totalHumanDurationMs / totalDurationMs : null
  return {
    count: tasks.length,
    totalDuration: formatDurationMs(totalDurationMs),
    totalHumanDuration: formatDurationMs(totalHumanDurationMs),
    speedup: formatSpeedup(speedup),
    avgRate: formatTokensPerSec(avgRate),
  }
})

function applyCustom(): void {
  void analytics.applyCustomRange(draftFrom.value, draftTo.value)
}

onMounted(async () => {
  await Promise.allSettled([
    projectsStore.loaded ? Promise.resolve() : projectsStore.load(),
    roster.agents.length > 0 ? Promise.resolve() : roster.load(),
    providersStore.providers.length > 0 ? Promise.resolve() : providersStore.load(),
    analytics.load(),
  ])
})
</script>

<template>
  <section :class="PAGE_CLASSES">
    <div class="flex min-w-0 flex-col gap-5">
    <UiPageHeader :title="PAGE_TITLE" :subtitle="PAGE_SUBTITLE">
      <template #actions>
        <UiBadge status="lote" :label="COST_BADGE_LABEL" />
        <UiButton variant="quiet" size="sm" :disabled="loading" @press="analytics.load()">
          {{ loading ? t('usage.analytics.refreshing') : t('usage.analytics.refresh') }}
        </UiButton>
      </template>
    </UiPageHeader>

    <div class="flex flex-wrap items-center justify-between gap-3">
      <div class="flex flex-wrap items-center gap-3">
        <UiSegmented v-model="periodModel" :options="PERIOD_OPTIONS" :label="t('usage.analytics.periodAria')" wrap />

        <div v-if="period === 'custom'" class="flex flex-wrap items-center gap-2">
          <label class="flex items-center gap-1.5 text-caption text-muted">
            <span>{{ t('usage.analytics.fromLabel') }}</span>
            <input v-model="draftFrom" type="date" :aria-label="t('usage.analytics.fromAria')" :class="DATE_INPUT_CLASSES" />
          </label>
          <label class="flex items-center gap-1.5 text-caption text-muted">
            <span>{{ t('usage.analytics.toLabel') }}</span>
            <input v-model="draftTo" type="date" :aria-label="t('usage.analytics.toAria')" :class="DATE_INPUT_CLASSES" />
          </label>
          <UiButton variant="primary" size="lg" :disabled="loading || !draftFrom || !draftTo" @press="applyCustom">
            {{ t('usage.analytics.apply') }}
          </UiButton>
        </div>
      </div>

      <div class="flex flex-wrap items-center gap-2">
        <UiSelect v-model="projectModel" :options="projectOptions" :label="t('usage.analytics.filterProjectAria')" class="w-44 max-w-full" />
        <UiSelect v-model="providerModel" :options="providerOptions" :label="t('usage.analytics.filterProviderAria')" class="w-44 max-w-full" />
      </div>
    </div>

    <div
      v-if="agentOptions.length > 1"
      class="flex flex-wrap items-center gap-1.5"
      role="group"
      :aria-label="t('usage.analytics.filterAgentAria')"
    >
      <button
        v-for="option in agentOptions"
        :key="option.value"
        type="button"
        class="inline-flex cursor-pointer items-center gap-1.5 rounded-full border px-2.5 py-1 text-caption transition-colors"
        :class="
          agentModel === option.value
            ? 'border-ink bg-ink text-bg font-semibold'
            : 'border-line bg-surface text-ink hover:bg-hover'
        "
        :aria-pressed="agentModel === option.value"
        @click="agentModel = option.value"
      >
        <AgentPortrait v-if="option.value !== ALL_VALUE" :who="option.value" :size="18" />
        <span>{{ option.label }}</span>
      </button>
    </div>

    <div class="flex flex-wrap items-center justify-between gap-2 rounded-md border border-line bg-surface-2 px-3.5 py-2 text-caption text-muted">
      <span>{{ data?.costDisclaimer ?? COST_DISCLAIMER_DEFAULT }}</span>
      <span v-if="data" class="tabular-nums text-meta">
        {{ data.range.from }} → {{ data.range.to }} ({{ data.range.timezone }}, {{ data.range.offset }}) · {{ t('usage.analytics.tableVersion') }}
        {{ data.pricingVersion }}
      </span>
    </div>

    <UiNotice v-if="error !== null" :text="error" @close="error = null" />

    <div v-if="loading && !data" class="flex flex-col gap-4">
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <UiSkeleton v-for="n in 4" :key="n" type="card" />
      </div>
      <div class="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <UiSkeleton type="card" />
        <UiSkeleton type="card" />
      </div>
    </div>

    <UiEmpty v-else-if="!loading && isEmpty" :title="EMPTY_TITLE" :text="EMPTY_TEXT" />

    <template v-else-if="data">
      <div class="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
        <article :class="CARD_CLASSES">
          <p class="text-caption text-muted">{{ t('usage.analytics.totalTokens') }}</p>
          <p class="text-section font-semibold tabular-nums text-ink">
            {{ formatTokenCount(data.totals.totalTokens) }}
          </p>
          <p class="text-meta tabular-nums text-muted">
            {{ t('usage.analytics.inOutShort', { input: formatTokenCount(data.totals.inputTokens), output: formatTokenCount(data.totals.outputTokens) }) }}
            <template v-if="data.totals.thoughtTokens > 0">
              · {{ t('usage.analytics.thoughtShort', { thought: formatTokenCount(data.totals.thoughtTokens) }) }}
            </template>
          </p>
        </article>

        <article :class="CARD_CLASSES">
          <p class="text-caption text-muted">{{ COST_BADGE_LABEL }}</p>
          <p class="text-section font-semibold tabular-nums text-ink">
            {{ formatEstimatedUsd(data.totals.costUsdEstimated) }}
          </p>
          <p class="text-meta text-muted">
            <template v-if="data.totals.unpricedTurns > 0">
              {{ t('usage.analytics.unpricedTurnsCount', { count: data.totals.unpricedTurns }, data.totals.unpricedTurns) }}
            </template>
            <template v-else>
              {{ t('usage.analytics.allPricedTurns', { count: INT_FORMAT.format(data.totals.pricedTurns) }, data.totals.pricedTurns) }}
            </template>
          </p>
        </article>

        <article :class="CARD_CLASSES">
          <p class="text-caption text-muted">{{ t('usage.analytics.savingsTitle') }}</p>
          <p class="text-section font-semibold tabular-nums text-ok">
            {{ data.savings.savingsPercent.toFixed(1) }}%
          </p>
          <p class="text-meta tabular-nums text-muted">
            {{ t('usage.analytics.savingsDetail', { amount: formatEstimatedUsd(data.savings.totalSavingsUsd), percent: data.savings.cacheHitPercent.toFixed(1) }) }}
          </p>
        </article>

        <article :class="CARD_CLASSES">
          <p class="text-caption text-muted">{{ t('usage.analytics.turnsAndTime') }}</p>
          <p class="text-section font-semibold tabular-nums text-ink">
            {{ INT_FORMAT.format(data.totals.turns) }}
          </p>
          <p class="text-meta tabular-nums text-muted">
            {{ t('usage.analytics.durationLabel', { duration: formatDurationMs(data.totals.durationMs) }) }}
            <template v-if="data.totals.fallbackTurns > 0">
              · {{ t('usage.analytics.fallbackCount', { count: data.totals.fallbackTurns }, data.totals.fallbackTurns) }}
            </template>
          </p>
        </article>
      </div>

      <div
        v-if="data.totals.unpricedTurns > 0"
        class="rounded-md border border-line bg-warn-soft px-3.5 py-2 text-caption text-warn-text"
      >
        {{ t('usage.analytics.unpricedNoticePre', { count: data.totals.unpricedTurns }, data.totals.unpricedTurns) }}
        <strong>{{ UNPRICED_COST_LABEL }}</strong> {{ t('usage.analytics.unpricedNoticePost') }}
      </div>

      <div class="grid grid-cols-1 gap-4 xl:grid-cols-2">
        <section :class="SECTION_CARD_CLASSES">
          <div class="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 class="text-lead text-ink">{{ t('usage.analytics.dailyByProviderTitle') }}</h2>
              <p class="text-meta text-muted">
                {{ t('usage.analytics.dailyByProviderSubtitle', { timezone: data.range.timezone, offset: data.range.offset }) }}
              </p>
            </div>
            <UiSegmented v-model="chartMetric" :options="CHART_METRIC_OPTIONS" :label="t('usage.analytics.chartMetricAria')" />
          </div>

          <div class="flex flex-wrap items-center gap-3 text-meta text-muted">
            <span
              v-for="(providerId, index) in providerOrder"
              :key="providerId"
              class="inline-flex items-center gap-1.5"
            >
              <span class="size-2.5 rounded-sm" :class="providerBarClass(providerId, index)" aria-hidden="true" />
              <span class="text-ink">{{ providerLabel(providerId) }}</span>
            </span>
          </div>

          <div v-if="stackedDays.length > 0" ref="stackedChartWrapperRef" class="relative">
            <div
              class="flex h-48 items-end gap-1.5 overflow-x-auto border-b border-line pt-4 pb-1"
              role="img"
              :aria-label="t('usage.analytics.dailyStackedAria')"
            >
              <div
                v-for="day in stackedDays"
                :key="day.date"
                class="flex h-full min-w-8 flex-1 cursor-pointer flex-col items-center justify-end gap-1"
                @mouseenter="onStackedDayMove(day, $event)"
                @mousemove="onStackedDayMove(day, $event)"
                @mouseleave="onStackedDayLeave"
              >
                <div class="flex h-36 w-full max-w-10 flex-col-reverse justify-start gap-px overflow-hidden rounded-t-sm bg-surface-2">
                  <div
                    v-for="segment in day.segments"
                    :key="segment.providerId"
                    class="w-full transition-[height] duration-150 ease-out motion-reduce:transition-none"
                    :class="segment.colorClass"
                    :style="{ height: `${segment.heightPercent}%` }"
                  />
                </div>
                <span class="text-tiny tabular-nums text-muted">{{ day.shortLabel }}</span>
              </div>
            </div>
            <div
              v-if="hoveredStackedDay && hoveredStackedPos"
              class="pointer-events-none absolute z-20 flex min-w-44 flex-col gap-1 whitespace-nowrap rounded-md border border-line bg-surface px-2.5 py-2 text-caption tabular-nums text-muted shadow-paper"
              :style="hoveredStackedTooltipStyle"
            >
              <div class="flex items-center justify-between gap-3">
                <strong class="text-ink">{{ hoveredStackedDay.date }}</strong>
                <span class="font-semibold text-ink">{{ hoveredStackedDay.totalFormatted }}</span>
              </div>
              <div
                v-for="segment in hoveredStackedDay.segments"
                :key="segment.providerId"
                class="flex items-center justify-between gap-3 text-meta"
              >
                <span class="inline-flex items-center gap-1.5">
                  <span class="size-2 rounded-sm" :class="segment.colorClass" aria-hidden="true" />
                  <span>{{ segment.label }}</span>
                </span>
                <span class="font-mono text-ink">{{ segment.formattedValue }}</span>
              </div>
            </div>
          </div>
        </section>

        <section :class="SECTION_CARD_CLASSES">
          <div>
            <h2 class="text-lead text-ink">{{ t('usage.analytics.tokensByAgentTitle') }}</h2>
            <p class="text-meta text-muted">{{ t('usage.analytics.tokensByAgentSubtitle') }}</p>
          </div>
          <div v-if="agentPieSlices.length > 0" class="flex flex-col items-center gap-4 sm:flex-row sm:items-center">
            <div ref="pieChartWrapperRef" class="relative grid size-48 shrink-0 place-items-center">
              <svg viewBox="0 0 200 200" class="size-48 -rotate-90" role="img" :aria-label="t('usage.analytics.agentPieAria')">
                <circle
                  v-for="slice in agentPieSlices"
                  :key="slice.agentId"
                  cx="100"
                  cy="100"
                  :r="PIE_RADIUS"
                  fill="none"
                  :stroke="slice.color"
                  :stroke-width="hoveredPieAgent === slice.agentId ? 32 : 26"
                  :stroke-dasharray="slice.dashArray"
                  :stroke-dashoffset="slice.dashOffset"
                  class="cursor-pointer transition-[stroke-width,opacity] duration-150 ease-out motion-reduce:transition-none"
                  :opacity="hoveredPieAgent && hoveredPieAgent !== slice.agentId ? 0.45 : 1"
                  @mouseenter="onPieSliceMove(slice, $event)"
                  @mousemove="onPieSliceMove(slice, $event)"
                  @mouseleave="onPieSliceLeave"
                  @click="agentModel = agentModel === slice.agentId ? ALL_VALUE : slice.agentId"
                />
              </svg>
              <div class="pointer-events-none absolute inset-0 flex flex-col items-center justify-center px-6 text-center">
                <template v-if="hoveredPieSlice">
                  <span class="max-w-full truncate text-tiny text-muted">{{ hoveredPieSlice.name }}</span>
                  <span class="text-card-title font-semibold tabular-nums text-ink">
                    {{ formatTokenCount(hoveredPieSlice.tokens) }}
                  </span>
                  <span class="text-tiny font-semibold tabular-nums text-muted">
                    {{ hoveredPieSlice.percent.toFixed(1) }}%
                  </span>
                </template>
                <template v-else>
                  <span class="text-tiny text-muted">{{ t('usage.analytics.totalLabel') }}</span>
                  <span class="text-card-title font-semibold tabular-nums text-ink">
                    {{ formatTokenCount(data.totals.totalTokens) }}
                  </span>
                </template>
              </div>
              <div
                v-if="hoveredPieSlice && hoveredPiePos"
                class="pointer-events-none absolute z-20 flex items-center gap-1.5 whitespace-nowrap rounded-md border border-line bg-surface px-2.5 py-1.5 text-caption tabular-nums text-muted shadow-paper"
                :style="hoveredPieTooltipStyle"
              >
                <span class="size-2 rounded-full" :style="{ backgroundColor: hoveredPieSlice.color }" aria-hidden="true" />
                <strong class="text-ink">{{ hoveredPieSlice.name }}</strong>
                <span>· {{ formatTokenCount(hoveredPieSlice.tokens) }}</span>
                <span class="font-semibold text-ink">({{ hoveredPieSlice.percent.toFixed(1) }}%)</span>
              </div>
            </div>
            <ul class="flex min-w-0 flex-1 flex-col gap-1.5 self-stretch justify-center">
              <li
                v-for="slice in agentPieSlices"
                :key="slice.agentId"
                class="flex cursor-pointer items-center gap-2 rounded-sm px-2 py-1 text-caption transition-colors hover:bg-surface-2"
                :class="hoveredPieAgent === slice.agentId && 'bg-surface-2'"
                @mouseenter="hoveredPieAgent = slice.agentId"
                @mouseleave="hoveredPieAgent = null"
                @click="agentModel = agentModel === slice.agentId ? ALL_VALUE : slice.agentId"
              >
                <span class="size-2.5 shrink-0 rounded-full" :style="{ backgroundColor: slice.color }" aria-hidden="true" />
                <AgentPortrait :who="slice.agentId" :size="20" class="shrink-0" />
                <span class="min-w-0 flex-1 truncate font-medium text-ink">{{ slice.name }}</span>
                <span class="shrink-0 font-mono text-meta tabular-nums text-muted">{{ formatTokenCount(slice.tokens) }}</span>
                <span class="w-12 shrink-0 text-right text-meta font-semibold tabular-nums text-ink">{{ slice.percent.toFixed(1) }}%</span>
              </li>
            </ul>
          </div>
          <p v-else class="text-caption text-muted">{{ t('usage.analytics.noAgentTokens') }}</p>
        </section>
      </div>

      <section :class="SECTION_CARD_CLASSES">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 class="text-lead text-ink">{{ t('usage.analytics.tokensOverTimeTitle') }}</h2>
            <p class="text-meta text-muted">
              {{ t('usage.analytics.tokensOverTimeSubtitle') }}
            </p>
          </div>
          <div class="flex flex-wrap items-center gap-3 text-meta text-muted">
            <span class="inline-flex items-center gap-1.5">
              <span class="h-0.5 w-4 rounded-full bg-accent" aria-hidden="true" />
              <span class="text-ink">{{ t('usage.analytics.totalTokens') }}</span>
            </span>
            <span class="inline-flex items-center gap-1.5">
              <span class="h-0.5 w-4 border-t-2 border-dashed border-ok" aria-hidden="true" />
              <span class="text-ink">{{ t('usage.analytics.outputPlusThought') }}</span>
            </span>
          </div>
        </div>

        <div v-if="tokenLineChart" ref="lineChartWrapperRef" class="relative">
          <div class="w-full overflow-x-auto">
            <svg
              :viewBox="`0 0 ${LINE_CHART_W} ${LINE_CHART_H}`"
              class="h-48 w-full min-w-[460px]"
              role="img"
              :aria-label="t('usage.analytics.tokensLineAria')"
            >
              <defs>
                <linearGradient id="vokia-tokens-area" x1="0" y1="0" x2="0" y2="1">
                  <stop offset="0%" stop-color="var(--color-accent)" stop-opacity="0.22" />
                  <stop offset="100%" stop-color="var(--color-accent)" stop-opacity="0.01" />
                </linearGradient>
              </defs>

              <g v-for="tick in tokenLineChart.yTicks" :key="tick.label">
                <line
                  :x1="LINE_PAD_L"
                  :x2="LINE_CHART_W - LINE_PAD_R"
                  :y1="tick.y"
                  :y2="tick.y"
                  stroke="var(--color-line)"
                  stroke-dasharray="3 3"
                />
                <text
                  :x="LINE_PAD_L - 8"
                  :y="tick.y + 3.5"
                  text-anchor="end"
                  fill="var(--color-muted)"
                  font-size="10"
                >
                  {{ tick.label }}
                </text>
              </g>

              <path :d="tokenLineChart.areaPath" fill="url(#vokia-tokens-area)" />
              <polyline
                :points="tokenLineChart.totalLine"
                fill="none"
                stroke="var(--color-accent)"
                stroke-width="2.2"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
              <polyline
                :points="tokenLineChart.outputLine"
                fill="none"
                stroke="var(--color-ok)"
                stroke-width="1.6"
                stroke-dasharray="4 3"
                stroke-linecap="round"
                stroke-linejoin="round"
              />

              <g v-for="pt in tokenLineChart.points" :key="pt.date">
                <text
                  v-if="pt.index % tokenLineChart.xLabelStep === 0 || pt.index === tokenLineChart.points.length - 1"
                  :x="pt.x"
                  :y="tokenLineChart.plotBottom + 16"
                  text-anchor="middle"
                  fill="var(--color-muted)"
                  font-size="10"
                >
                  {{ pt.shortLabel }}
                </text>
                <circle
                  :cx="pt.x"
                  :cy="pt.yTotal"
                  :r="hoveredLineIndex === pt.index ? 5 : 3.2"
                  fill="var(--color-accent)"
                  stroke="var(--color-surface)"
                  stroke-width="1.5"
                  class="pointer-events-none transition-[r] duration-100 ease-out motion-reduce:transition-none"
                />
                <circle
                  :cx="pt.x"
                  :cy="pt.yTotal"
                  r="10"
                  fill="transparent"
                  class="cursor-pointer"
                  @mouseenter="onLinePointEnter(pt.index, $event)"
                  @mouseleave="onLinePointLeave"
                />
              </g>
            </svg>
          </div>
          <div
            v-if="hoveredLineIndex !== null && hoveredLinePos && tokenLineChart.points[hoveredLineIndex]"
            class="pointer-events-none absolute z-20 whitespace-nowrap rounded-md border border-line bg-surface px-2.5 py-1.5 text-caption tabular-nums text-muted shadow-paper"
            :style="hoveredLineTooltipStyle"
          >
            <strong class="text-ink">{{ tokenLineChart.points[hoveredLineIndex].date }}</strong>
            · {{ t('usage.analytics.lineTooltip', {
              total: formatTokenCount(tokenLineChart.points[hoveredLineIndex].totalTokens),
              output: formatTokenCount(tokenLineChart.points[hoveredLineIndex].outputTotal),
              turns: tokenLineChart.points[hoveredLineIndex].turns,
              duration: tokenLineChart.points[hoveredLineIndex].duration,
              cost: tokenLineChart.points[hoveredLineIndex].cost,
            }) }}
          </div>
        </div>
        <p v-else class="text-caption text-muted">{{ t('usage.analytics.noDailyData') }}</p>
      </section>

      <section :class="SECTION_CARD_CLASSES">
        <div class="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 class="text-lead text-ink">{{ t('usage.analytics.tasksStatsTitle') }}</h2>
            <p class="text-meta text-muted">
              {{ t('usage.analytics.tasksStatsSubtitle') }}
            </p>
          </div>
          <div class="flex flex-wrap items-center gap-2">
            <div v-if="taskSummary.count > 0" class="flex flex-wrap items-center gap-2 text-meta tabular-nums text-muted">
              <span>{{ t('usage.analytics.taskCount', { count: taskSummary.count }, taskSummary.count) }}</span>
              <span>· {{ t('usage.analytics.humanEst') }} <strong class="text-ink">{{ taskSummary.totalHumanDuration }}</strong></span>
              <span>{{ t('usage.analytics.vsAi') }} <strong class="text-ok">{{ taskSummary.totalDuration }}</strong></span>
              <span v-if="taskSummary.speedup !== '—'" class="rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-tiny font-semibold text-ok">
                {{ t('usage.analytics.faster', { speedup: taskSummary.speedup }) }}
              </span>
              <span>· {{ t('usage.analytics.avgRate', { rate: taskSummary.avgRate }) }}</span>
            </div>
            <template v-if="enrichedTasks.length > 0">
              <UiSegmented v-model="taskChartMode" :options="TASK_CHART_MODE_OPTIONS" :label="t('usage.analytics.taskChartModeAria')" />
              <UiSegmented v-model="taskChartMetric" :options="TASK_CHART_METRIC_OPTIONS" :label="t('usage.analytics.taskChartMetricAria')" />
            </template>
          </div>
        </div>

        <div v-if="enrichedTasks.length > 0" ref="taskChartWrapperRef" class="relative rounded-md border border-line bg-surface-2/40 p-3.5">
          <div v-if="taskChartMode === 'effort'" class="flex flex-col gap-2">
            <div class="flex flex-wrap items-center justify-between gap-2 text-meta text-muted">
              <div class="flex flex-wrap items-center gap-3">
                <span>{{ t('usage.analytics.effortDistHint') }}</span>
                <div v-if="taskChartMetric === 'human_vs_ai'" class="flex items-center gap-3">
                  <span class="inline-flex items-center gap-1">
                    <span class="size-2.5 rounded-sm bg-muted/45" aria-hidden="true" />
                    <span class="text-ink">{{ t('usage.analytics.humanEst') }}</span>
                  </span>
                  <span class="inline-flex items-center gap-1">
                    <span class="size-2.5 rounded-sm bg-ok" aria-hidden="true" />
                    <span class="text-ink">{{ t('usage.analytics.aiReal') }}</span>
                  </span>
                </div>
              </div>
              <button
                v-if="selectedEffortFilter !== null"
                type="button"
                class="cursor-pointer rounded-sm border border-line bg-surface px-2 py-0.5 text-tiny font-medium text-ink hover:bg-hover"
                @click="selectedEffortFilter = null"
              >
                {{ t('usage.analytics.clearEffortFilter', { level: selectedEffortFilter }) }}
              </button>
            </div>
            <div
              class="flex h-44 items-end gap-3 border-b border-line pt-4 pb-1"
              role="img"
              :aria-label="t('usage.analytics.taskEffortChartAria')"
            >
              <button
                v-for="bucket in taskEffortBuckets"
                :key="bucket.meta.level"
                type="button"
                class="flex h-full min-w-12 flex-1 cursor-pointer flex-col items-center justify-end gap-1 rounded-sm px-1 transition-opacity"
                :class="selectedEffortFilter !== null && selectedEffortFilter !== bucket.meta.level ? 'opacity-45' : 'opacity-100'"
                @mouseenter="onEffortBucketMove(bucket, $event)"
                @mousemove="onEffortBucketMove(bucket, $event)"
                @mouseleave="onTaskChartLeave"
                @click="toggleEffortFilter(bucket.meta.level)"
              >
                <span class="text-tiny font-medium tabular-nums text-muted">
                  {{ bucket.count > 0 ? (taskChartMetric === 'human_vs_ai' && bucket.speedup ? `${bucket.count} · ${formatSpeedup(bucket.speedup)}` : t('usage.analytics.taskCount', { count: bucket.count }, bucket.count)) : '—' }}
                </span>
                <div
                  v-if="taskChartMetric === 'human_vs_ai'"
                  class="flex h-28 w-full max-w-16 items-end justify-center gap-1 rounded-t-sm bg-surface-2 px-1"
                >
                  <div
                    class="w-1/2 rounded-t-sm bg-muted/45 transition-[height] duration-150 ease-out motion-reduce:transition-none"
                    :style="{ height: `${bucket.humanHeightPercent}%` }"
                  />
                  <div
                    class="w-1/2 rounded-t-sm bg-ok transition-[height] duration-150 ease-out motion-reduce:transition-none"
                    :style="{ height: `${bucket.aiHeightPercent}%` }"
                  />
                </div>
                <div v-else class="flex h-28 w-full max-w-14 items-end overflow-hidden rounded-t-sm bg-surface-2">
                  <div
                    class="w-full rounded-t-sm transition-[height] duration-150 ease-out motion-reduce:transition-none"
                    :class="bucket.meta.barClass"
                    :style="{ height: `${bucket.heightPercent}%` }"
                  />
                </div>
                <div class="flex flex-col items-center leading-tight">
                  <span class="font-mono text-caption font-semibold text-ink">Fib {{ bucket.meta.level }}</span>
                  <span class="text-tiny text-muted">{{ bucket.meta.label }} ({{ bucket.meta.humanLabel }})</span>
                </div>
              </button>
            </div>
          </div>

          <div v-else class="flex flex-col gap-2">
            <div class="flex flex-wrap items-center justify-between gap-2 text-meta text-muted">
              <span>
                {{ t('usage.analytics.topTasksPrefix', { count: taskBarItems.length }) }}
                {{ taskChartMetric === 'tokens' ? t('usage.analytics.topTasksTokens') : taskChartMetric === 'duration' ? t('usage.analytics.topTasksDuration') : t('usage.analytics.topTasksHumanVsAi') }}{{ t('usage.analytics.topTasksSuffix') }}
              </span>
              <div v-if="taskChartMetric === 'human_vs_ai'" class="flex items-center gap-3">
                <span class="inline-flex items-center gap-1">
                  <span class="size-2.5 rounded-sm bg-muted/45" aria-hidden="true" />
                  <span class="text-ink">{{ t('usage.analytics.humanEst') }}</span>
                </span>
                <span class="inline-flex items-center gap-1">
                  <span class="size-2.5 rounded-sm bg-ok" aria-hidden="true" />
                  <span class="text-ink">{{ t('usage.analytics.aiReal') }}</span>
                </span>
              </div>
            </div>
            <div class="flex flex-col gap-1.5" role="img" :aria-label="t('usage.analytics.taskBarsAria')">
              <div
                v-for="item in taskBarItems"
                :key="item.cardId"
                class="flex cursor-pointer items-center gap-2.5 rounded-sm px-1.5 py-1 transition-colors hover:bg-surface"
                @mouseenter="onTaskBarMove(item, $event)"
                @mousemove="onTaskBarMove(item, $event)"
                @mouseleave="onTaskChartLeave"
              >
                <span
                  class="w-9 shrink-0 rounded-sm border px-1 py-0.5 text-center font-mono text-tiny font-semibold"
                  :class="item.effort.badgeClass"
                >
                  F{{ item.effort.level }}
                </span>
                <div class="flex w-44 shrink-0 items-center gap-1.5 truncate text-caption">
                  <span class="shrink-0 font-mono text-tiny text-muted">{{ item.code }}</span>
                  <span class="truncate font-medium text-ink">{{ item.title }}</span>
                </div>
                <div v-if="taskChartMetric === 'human_vs_ai'" class="flex min-w-0 flex-1 flex-col gap-0.5">
                  <div class="h-2 w-full overflow-hidden rounded-sm bg-surface-2">
                    <div
                      class="h-full rounded-sm bg-muted/45 transition-[width] duration-150 ease-out motion-reduce:transition-none"
                      :style="{ width: `${item.humanWidthPercent}%` }"
                    />
                  </div>
                  <div class="h-2 w-full overflow-hidden rounded-sm bg-surface-2">
                    <div
                      class="h-full rounded-sm bg-ok transition-[width] duration-150 ease-out motion-reduce:transition-none"
                      :style="{ width: `${item.aiWidthPercent}%` }"
                    />
                  </div>
                </div>
                <div v-else class="h-3.5 min-w-0 flex-1 overflow-hidden rounded-sm bg-surface-2">
                  <div
                    class="h-full rounded-sm transition-[width] duration-150 ease-out motion-reduce:transition-none"
                    :class="item.effort.barClass"
                    :style="{ width: `${item.widthPercent}%` }"
                  />
                </div>
                <span class="w-28 shrink-0 text-right font-mono text-meta tabular-nums text-ink">
                  {{ item.metricFormatted }}
                </span>
              </div>
            </div>
          </div>

          <div
            v-if="hoveredEffortBucket && hoveredTaskChartPos"
            class="pointer-events-none absolute z-20 flex min-w-56 max-w-80 flex-col gap-1 rounded-md border border-line bg-surface px-2.5 py-2 text-caption tabular-nums text-muted shadow-paper"
            :style="hoveredTaskChartTooltipStyle"
          >
            <div class="flex items-center justify-between gap-3">
              <strong class="text-ink">{{ t('usage.analytics.effortTooltipHeader', { level: hoveredEffortBucket.meta.level, label: hoveredEffortBucket.meta.label }) }}</strong>
              <span class="font-semibold text-ink">{{ t('usage.analytics.taskCount', { count: hoveredEffortBucket.count }, hoveredEffortBucket.count) }}</span>
            </div>
            <div class="flex items-center justify-between gap-3 text-meta">
              <span>{{ t('usage.analytics.humanVsAiLabel') }}</span>
              <span class="font-mono text-ink">
                {{ formatDurationMs(hoveredEffortBucket.totalHumanDurationMs) }} → {{ formatDurationMs(hoveredEffortBucket.totalDurationMs) }}
                <strong v-if="hoveredEffortBucket.speedup" class="text-ok">({{ formatSpeedup(hoveredEffortBucket.speedup) }})</strong>
              </span>
            </div>
            <div class="flex items-center justify-between gap-3 text-meta">
              <span>{{ t('usage.analytics.colTokens') }}</span>
              <span class="font-mono text-ink">{{ formatTokenCount(hoveredEffortBucket.totalTokens) }}</span>
            </div>
            <div class="flex items-center justify-between gap-3 text-meta">
              <span>{{ t('usage.analytics.turnsLabel') }}</span>
              <span class="font-mono text-ink">{{ INT_FORMAT.format(hoveredEffortBucket.totalTurns) }}</span>
            </div>
            <div v-if="hoveredEffortBucket.totalCostUsd !== null" class="flex items-center justify-between gap-3 text-meta">
              <span>{{ t('usage.analytics.apiEquivLabel') }}</span>
              <span class="font-mono text-ink">{{ formatEstimatedUsd(hoveredEffortBucket.totalCostUsd) }}</span>
            </div>
            <div v-if="hoveredEffortBucket.sampleTitles.length > 0" class="mt-0.5 border-t border-line pt-1 text-tiny text-muted">
              <div v-for="title in hoveredEffortBucket.sampleTitles" :key="title" class="truncate">
                • {{ title }}
              </div>
            </div>
          </div>

          <div
            v-if="hoveredTaskBar && hoveredTaskChartPos"
            class="pointer-events-none absolute z-20 flex min-w-56 max-w-80 flex-col gap-1 rounded-md border border-line bg-surface px-2.5 py-2 text-caption tabular-nums text-muted shadow-paper"
            :style="hoveredTaskChartTooltipStyle"
          >
            <div class="flex items-center justify-between gap-2">
              <strong class="truncate text-ink">{{ hoveredTaskBar.code }} · {{ hoveredTaskBar.title }}</strong>
              <span class="shrink-0 font-mono text-tiny font-semibold text-ink">
                Fib {{ hoveredTaskBar.effort.level }}{{ hoveredTaskBar.effortEstimated ? ` ${t('usage.analytics.estSuffix')}` : '' }}
              </span>
            </div>
            <div class="flex items-center justify-between gap-3 text-meta">
              <span>{{ t('usage.analytics.humanVsAiLabel') }}</span>
              <span class="font-mono text-ink">
                {{ formatDurationMs(hoveredTaskBar.humanDurationMs) }} → {{ formatDurationMs(hoveredTaskBar.durationMs) }}
                <strong v-if="hoveredTaskBar.speedup" class="text-ok">({{ formatSpeedup(hoveredTaskBar.speedup) }})</strong>
              </span>
            </div>
            <div class="flex items-center justify-between gap-3 text-meta">
              <span>{{ t('usage.analytics.tokensTurnsLabel') }}</span>
              <span class="font-mono text-ink">{{ formatTokenCount(hoveredTaskBar.totalTokens) }} · {{ t('usage.analytics.turnsCount', { count: hoveredTaskBar.turns }, hoveredTaskBar.turns) }}</span>
            </div>
            <div class="flex items-center justify-between gap-3 text-meta">
              <span>{{ t('usage.analytics.rateApiLabel') }}</span>
              <span class="font-mono text-ink">{{ hoveredTaskBar.rate }} · {{ hoveredTaskBar.cost }}</span>
            </div>
          </div>
        </div>

        <UiTable v-if="taskRows.length > 0" :columns="TASK_COLUMNS" :rows="taskRows" :min-width="760">
          <template #cell-task="{ row }">
            <div class="flex min-w-0 flex-col">
              <div class="flex items-center gap-1.5">
                <span class="shrink-0 rounded-sm bg-surface-2 px-1.5 py-0.5 font-mono text-tiny font-semibold text-muted">{{ row.code }}</span>
                <span class="truncate font-medium text-ink">{{ row.title }}</span>
              </div>
              <span v-if="row.project" class="text-tiny text-muted">{{ row.project }}</span>
            </div>
          </template>
          <template #cell-effort="{ row }">
            <span
              class="inline-flex items-center gap-1 rounded-sm border px-1.5 py-0.5 font-mono text-tiny font-semibold"
              :class="String(row.effortBadgeClass)"
              :title="row.effortEstimated ? t('usage.analytics.effortEstimatedTitle') : t('usage.analytics.effortDefinedTitle')"
            >
              Fib {{ row.effortLevel }} · {{ row.effortLabel }}{{ row.effortEstimated ? ` ${t('usage.analytics.estSuffix')}` : '' }}
            </span>
          </template>
          <template #cell-comparison="{ row }">
            <div class="flex items-center justify-end gap-1.5 tabular-nums">
              <span class="text-muted">{{ row.humanDuration }} →</span>
              <span class="font-medium text-ink">{{ row.duration }}</span>
              <span v-if="row.speedup !== '—'" class="rounded-sm bg-surface-2 px-1 py-0.5 font-mono text-tiny font-semibold text-ok">
                {{ row.speedup }}
              </span>
            </div>
          </template>
          <template #cell-tokens="{ row }">
            <div class="flex flex-col items-end">
              <span class="font-medium text-ink">{{ row.tokens }}</span>
              <span class="text-tiny text-muted">{{ row.tokensDetail }}</span>
            </div>
          </template>
          <template #cell-cost="{ row }">
            <span :class="row.unpriced ? 'text-muted italic' : ''">{{ row.cost }}</span>
          </template>
        </UiTable>
        <p v-else class="text-caption text-muted">{{ t('usage.analytics.noTasksInPeriod') }}</p>
      </section>

      <div class="flex items-center">
        <UiButton variant="quiet" size="sm" @press="showDetailedTables = !showDetailedTables">
          {{ showDetailedTables ? t('usage.analytics.hideDetails') : t('usage.analytics.showDetails') }}
        </UiButton>
      </div>

      <template v-if="showDetailedTables">
        <div class="grid grid-cols-1 gap-4 xl:grid-cols-2">
        <section :class="SECTION_CARD_CLASSES">
          <h2 class="text-lead text-ink">{{ t('usage.analytics.byAgentTitle') }}</h2>
          <UiTable :columns="AGENT_COLUMNS" :rows="agentRows" :min-width="460">
            <template #cell-agent="{ row }">
              <span class="inline-flex items-center gap-2 font-medium text-ink">
                <AgentPortrait :who="String(row.agentId)" :size="20" class="shrink-0" />
                <span>{{ row.agent }}</span>
              </span>
            </template>
            <template #cell-cost="{ row }">
              <span :class="row.unpriced ? 'text-muted italic' : ''">{{ row.cost }}</span>
            </template>
          </UiTable>
        </section>

        <section :class="SECTION_CARD_CLASSES">
          <h2 class="text-lead text-ink">{{ t('usage.analytics.byModelTitle') }}</h2>
          <UiTable :columns="MODEL_COLUMNS" :rows="modelRows" :min-width="460">
            <template #cell-model="{ row }">
              <div class="flex flex-col">
                <span class="font-medium text-ink">{{ row.model }}</span>
                <span class="text-tiny text-muted">{{ row.provider }}</span>
              </div>
            </template>
            <template #cell-cost="{ row }">
              <span :class="row.unpriced ? 'text-muted italic' : ''">{{ row.cost }}</span>
            </template>
          </UiTable>
        </section>
      </div>

      <section :class="SECTION_CARD_CLASSES">
        <div class="flex flex-wrap items-baseline justify-between gap-2">
          <h2 class="text-lead text-ink">{{ t('usage.analytics.dailyTableTitle') }}</h2>
          <span class="text-meta text-muted">
            {{ t('usage.analytics.dailyTableMeta', { badge: COST_BADGE_LABEL }) }}
          </span>
        </div>
        <UiTable :columns="DAILY_COLUMNS" :rows="dailyRows" :min-width="760">
          <template #cell-cost="{ row }">
            <span :class="row.unpriced ? 'text-muted italic' : ''">{{ row.cost }}</span>
          </template>
        </UiTable>
      </section>
      </template>
    </template>
    </div>
  </section>
</template>
