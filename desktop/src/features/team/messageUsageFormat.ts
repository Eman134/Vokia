import { i18n, t } from '../../i18n'
import type { TurnUsage } from './events'

const THOUSAND = 1_000
const MILLION = 1_000_000
const CENT = 0.01
const MS_PER_SECOND = 1_000
const SECONDS_PER_MINUTE = 60

function formatInt(value: number): string {
  return new Intl.NumberFormat(i18n.global.locale.value).format(value)
}

export function formatTokenCount(value: number): string {
  if (!Number.isFinite(value) || value < 0) return '0'
  if (value < THOUSAND) return String(Math.round(value))
  if (value < MILLION) {
    return `${(value / THOUSAND).toFixed(1).replace(/\.0$/, '')}k`
  }
  return `${(value / MILLION).toFixed(1).replace(/\.0$/, '')}M`
}

export function turnTokens(usage: TurnUsage): number {
  const parts = [usage.inputTokens, usage.cachedInputTokens, usage.cacheWriteTokens, usage.outputTokens, usage.thoughtTokens]
  return parts.reduce<number>((total, part) => total + (part ?? 0), 0)
}

export function formatCostUsd(value?: number): string | null {
  if (value === undefined || !Number.isFinite(value) || value <= 0) {
    return null
  }
  if (value < CENT) {
    return `$${value.toFixed(4)}`
  }
  return `$${value.toFixed(2)}`
}

export function formatUsageModel(usage?: TurnUsage): string | null {
  return usage?.model?.trim() || null
}

export function formatThinkingDuration(thinkingMs?: number): string | null {
  if (thinkingMs === undefined || !Number.isFinite(thinkingMs) || thinkingMs < 0) {
    return null
  }
  const totalSeconds = Math.floor(Math.max(thinkingMs, MS_PER_SECOND) / MS_PER_SECOND)
  if (totalSeconds < SECONDS_PER_MINUTE) {
    return `${totalSeconds}s`
  }
  const minutes = Math.floor(totalSeconds / SECONDS_PER_MINUTE)
  const seconds = totalSeconds % SECONDS_PER_MINUTE
  return seconds === 0 ? `${minutes}m` : `${minutes}m ${seconds}s`
}

export type TokenSide = 'in' | 'out'

export interface TokenSplit {
  inputDegrees: number
  outputDegrees: number
  dominant: TokenSide
  label: string
}

const FULL_TURN_DEGREES = 360
// Garante que o lado minoritário (ex.: 2 in vs 864 out) continue visível no anel.
const MIN_SLICE_DEGREES = 20
const PERCENT = 100
const NEAR_FULL_PERCENT = 99

export function tokenSplit(usage?: TurnUsage): TokenSplit | null {
  const input = Math.max(usage?.inputTokens ?? 0, 0)
  const output = Math.max(usage?.outputTokens ?? 0, 0) + Math.max(usage?.thoughtTokens ?? 0, 0)
  const total = input + output
  if (!Number.isFinite(total) || total <= 0) return null

  const dominant: TokenSide = output > input ? 'out' : 'in'
  const dominantTokens = dominant === 'out' ? output : input
  const minorTokens = total - dominantTokens
  const minorDegrees =
    minorTokens === 0 ? 0 : Math.max((minorTokens / total) * FULL_TURN_DEGREES, MIN_SLICE_DEGREES)
  const dominantDegrees = FULL_TURN_DEGREES - minorDegrees

  const percent = (dominantTokens / total) * PERCENT
  const rounded = Math.round(percent)
  const shown = minorTokens === 0 ? '100%' : rounded > NEAR_FULL_PERCENT ? `>${NEAR_FULL_PERCENT}%` : `${rounded}%`

  return {
    inputDegrees: dominant === 'in' ? dominantDegrees : minorDegrees,
    outputDegrees: dominant === 'out' ? dominantDegrees : minorDegrees,
    dominant,
    label: `${shown} ${dominant}`,
  }
}

export interface UsageDetail {
  label: string
  value: string
}

export function formatUsageDetails(usage?: TurnUsage): UsageDetail[] {
  if (!usage) return []
  const details: UsageDetail[] = []
  const model = formatUsageModel(usage)
  if (model) details.push({ label: t('team.usage.model'), value: model })
  if (usage.inputTokens != null) {
    details.push({ label: t('team.usage.input'), value: t('team.usage.tokensValue', { count: formatInt(usage.inputTokens) }) })
  }
  if (usage.outputTokens != null) {
    details.push({ label: t('team.usage.output'), value: t('team.usage.tokensValue', { count: formatInt(usage.outputTokens) }) })
  }
  if (usage.cachedInputTokens != null && usage.cachedInputTokens > 0) {
    details.push({ label: t('team.usage.cacheRead'), value: t('team.usage.tokensValue', { count: formatInt(usage.cachedInputTokens) }) })
  }
  if (usage.cacheWriteTokens != null && usage.cacheWriteTokens > 0) {
    details.push({ label: t('team.usage.cacheWrite'), value: t('team.usage.tokensValue', { count: formatInt(usage.cacheWriteTokens) }) })
  }
  if (usage.thoughtTokens != null && usage.thoughtTokens > 0) {
    details.push({ label: t('team.usage.thought'), value: t('team.usage.tokensValue', { count: formatInt(usage.thoughtTokens) }) })
  }
  if (usage.inputTokens != null || usage.outputTokens != null) {
    const total = (usage.inputTokens ?? 0) + (usage.outputTokens ?? 0) + (usage.thoughtTokens ?? 0)
    details.push({ label: t('team.usage.total'), value: t('team.usage.tokensValue', { count: formatInt(total) }) })
  }
  if (usage.apiCalls) details.push({ label: t('team.usage.apiCalls'), value: formatInt(usage.apiCalls) })
  const cost = formatCostUsd(usage.costUsd)
  if (cost !== null) details.push({ label: t('team.usage.cost'), value: cost })
  return details
}

export function formatUsageTooltip(usage?: TurnUsage): string {
  if (!usage) return ''
  const parts: string[] = []
  if (usage.provider?.trim()) {
    parts.push(`${t('team.usage.provider')}: ${usage.provider.trim()}`)
  }
  if (usage.model?.trim()) {
    parts.push(`${t('team.usage.model')}: ${usage.model.trim()}`)
  }
  if (usage.inputTokens != null) {
    parts.push(`${t('team.usage.input')}: ${t('team.usage.tokensValue', { count: formatInt(usage.inputTokens) })}`)
  }
  if (usage.cachedInputTokens != null && usage.cachedInputTokens > 0) {
    parts.push(`${t('team.usage.cache')}: ${t('team.usage.tokensValue', { count: formatInt(usage.cachedInputTokens) })}`)
  }
  if (usage.outputTokens != null) {
    parts.push(`${t('team.usage.output')}: ${t('team.usage.tokensValue', { count: formatInt(usage.outputTokens) })}`)
  }
  const cost = formatCostUsd(usage.costUsd)
  if (cost !== null) {
    parts.push(`${t('team.usage.cost')}: ${cost}`)
  }
  return parts.join(' · ')
}
