import { formatTokenCount } from '../../team/messageUsageFormat'
import type { DailyUsage } from '../usageAnalyticsApi'
import { formatDurationMs, formatEstimatedUsd } from '../useUsageAnalytics'
import { shortDateLabel } from './analyticsFormat'

export const LINE_CHART = { width: 680, height: 190, padLeft: 48, padRight: 16, padTop: 16, padBottom: 28 } as const
const Y_TICK_RATIOS = [0, 0.5, 1] as const
const MAX_X_LABELS = 8

export interface LinePoint {
  index: number
  date: string
  shortLabel: string
  x: number
  yTotal: number
  totalTokens: number
  outputTotal: number
  turns: number
  duration: string
  cost: string
}

export interface TokenLineChart {
  points: LinePoint[]
  totalLine: string
  outputLine: string
  areaPath: string
  yTicks: { y: number; label: string }[]
  xLabelStep: number
  plotBottom: number
}

function polyline(points: readonly { x: number; y: number }[]): string {
  return points.map((point) => `${point.x.toFixed(1)},${point.y.toFixed(1)}`).join(' ')
}

export function buildTokenLineChart(days: readonly DailyUsage[], locale: string): TokenLineChart | null {
  if (days.length === 0) return null
  const plotW = LINE_CHART.width - LINE_CHART.padLeft - LINE_CHART.padRight
  const plotH = LINE_CHART.height - LINE_CHART.padTop - LINE_CHART.padBottom
  const plotBottom = LINE_CHART.padTop + plotH
  const maxTokens = Math.max(1, ...days.map((day) => day.totalTokens))
  const xFor = (i: number) =>
    days.length === 1 ? LINE_CHART.padLeft + plotW / 2 : LINE_CHART.padLeft + (i / (days.length - 1)) * plotW
  const yFor = (value: number) => plotBottom - (value / maxTokens) * plotH

  const points = days.map((day, index): LinePoint => {
    const outputTotal = day.outputTokens + day.thoughtTokens
    return {
      index,
      date: day.date,
      shortLabel: shortDateLabel(day.date, locale),
      x: xFor(index),
      yTotal: yFor(day.totalTokens),
      totalTokens: day.totalTokens,
      outputTotal,
      turns: day.turns,
      duration: formatDurationMs(day.durationMs),
      cost: formatEstimatedUsd(day.costUsdEstimated),
    }
  })
  const totalLine = polyline(points.map((point) => ({ x: point.x, y: point.yTotal })))
  const outputLine = polyline(points.map((point) => ({ x: point.x, y: yFor(point.outputTotal) })))
  const baseY = plotBottom.toFixed(1)
  const edges = `L ${points.map((point) => `${point.x.toFixed(1)} ${point.yTotal.toFixed(1)}`).join(' L ')}`
  const areaPath = `M ${points[0]!.x.toFixed(1)} ${baseY} ${edges} L ${points.at(-1)!.x.toFixed(1)} ${baseY} Z`
  const yTicks = Y_TICK_RATIOS.map((ratio) => ({
    y: yFor(maxTokens * ratio),
    label: formatTokenCount(Math.round(maxTokens * ratio)),
  }))
  return { points, totalLine, outputLine, areaPath, yTicks, xLabelStep: Math.max(1, Math.ceil(points.length / MAX_X_LABELS)), plotBottom }
}
