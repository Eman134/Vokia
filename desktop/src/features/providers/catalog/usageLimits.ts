import { t } from '../../../i18n'
import type { ProviderPlanUsage, ProviderUsageWindow, UsageLimitEntry } from '../../team/events'
import { MAX_PERCENT, MS_PER_SECOND, clampPercent, isUsingCredits, isWindowExpired, mostRestrictiveWindow, toneOf } from '../../usage/usagePlans'
import type { ModelLimitBadge, ProviderQuotaSummary } from './catalogTypes'
import { stripModelEffortSuffix } from './reasoningEffort'

function formatLimitTimeHHMM(resetsAtSecs: number): string | null {
  if (!Number.isFinite(resetsAtSecs) || resetsAtSecs <= 0) return null
  const date = new Date(resetsAtSecs * MS_PER_SECOND)
  if (Number.isNaN(date.getTime())) return null
  return `${String(date.getHours()).padStart(2, '0')}:${String(date.getMinutes()).padStart(2, '0')}`
}

function isWindowExhausted(window: ProviderUsageWindow, nowMs: number): boolean {
  if (isWindowExpired(window, nowMs)) return false
  return window.percent >= MAX_PERCENT || Boolean(window.rejected)
}

// Limite registrado sem horário de volta usa o instante de liberação, em segundos como a janela de cota.
function limitResetSecs(limit: UsageLimitEntry): number {
  return limit.resetsAt ?? Math.floor(limit.releaseAtMs / MS_PER_SECOND)
}

function limitedUntil(resetsAtSecs: number): string {
  const time = formatLimitTimeHHMM(resetsAtSecs)
  return time ? t('providers.limitUntil', { time }) : t('providers.status.limitReached')
}

function isActiveLimit(entry: UsageLimitEntry, providerId: string, nowMs: number): boolean {
  return entry.providerId === providerId && entry.releaseAtMs > nowMs
}

export function providerQuotaSummary(
  providerId: string,
  usage: ProviderPlanUsage | undefined,
  activeLimits: readonly UsageLimitEntry[],
  nowMs: number,
): ProviderQuotaSummary | null {
  const providerLimit = activeLimits.find((entry) => isActiveLimit(entry, providerId, nowMs))
  if (!usage && !providerLimit) return null
  const usingCredits = usage ? isUsingCredits(usage) : false
  const worst = usage ? mostRestrictiveWindow(usage, nowMs) : null
  const usedPercent = worst ? clampPercent(worst.percent) : providerLimit ? MAX_PERCENT : 0
  const exhaustedReset = worst && isWindowExhausted(worst, nowMs) ? worst.resetsAt : providerLimit ? limitResetSecs(providerLimit) : null
  const limitedUntilLabel = usingCredits || exhaustedReset === null ? null : limitedUntil(exhaustedReset)
  return {
    usedPercent,
    remainingPercent: Math.max(0, MAX_PERCENT - usedPercent),
    usingCredits,
    limitedUntilLabel,
    tone: usingCredits ? 'accent' : limitedUntilLabel ? 'danger' : toneOf(usedPercent),
  }
}

function exhaustedBadge(usage: ProviderPlanUsage | undefined, resetsAtSecs: number): ModelLimitBadge {
  if (usage?.creditsAvailable === true) return { kind: 'credits', label: t('providers.usingCredits') }
  return { kind: 'limit', label: limitedUntil(resetsAtSecs) }
}

interface ModelLimitQuery {
  providerId: string
  baseModelId: string
  rawVariants: readonly string[]
  usage: ProviderPlanUsage | undefined
  activeLimits: readonly UsageLimitEntry[]
  nowMs: number
}

// Por ordem de precisão: grupo de cota do modelo (ex.: Gemini), limite registrado do modelo e, por fim, as janelas do provedor.
export function modelLimitBadge({ providerId, baseModelId, rawVariants, usage, activeLimits, nowMs }: ModelLimitQuery): ModelLimitBadge | null {
  const candidates = new Set([baseModelId.toLowerCase(), ...rawVariants.map((model) => model.toLowerCase())])
  const matchesCandidate = (model: string) => {
    const lower = model.toLowerCase()
    return candidates.has(lower) || [...candidates].some((candidate) => candidate.includes(lower) || lower.includes(candidate))
  }
  const group = usage?.groups?.find((candidate) => candidate.models?.some(matchesCandidate))
  if (group && isWindowExhausted(group.window, nowMs)) return exhaustedBadge(usage, group.window.resetsAt)

  const modelLimit = activeLimits.find(
    (entry) =>
      isActiveLimit(entry, providerId, nowMs) &&
      (candidates.has(entry.model.toLowerCase()) || stripModelEffortSuffix(entry.model).baseModelId.toLowerCase() === baseModelId.toLowerCase()),
  )
  if (modelLimit) return exhaustedBadge(usage, limitResetSecs(modelLimit))

  const windows = usage ? [usage.primary, usage.secondary, usage.tertiary].filter((window): window is ProviderUsageWindow => Boolean(window)) : []
  const exhausted = windows.find((window) => isWindowExhausted(window, nowMs))
  return exhausted ? exhaustedBadge(usage, exhausted.resetsAt) : null
}
