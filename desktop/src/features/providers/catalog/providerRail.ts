import { t } from '../../../i18n'
import type { ProviderPlanUsage, UsageLimitEntry } from '../../team/events'
import type { ProviderWithStatus } from '../providersApi'
import type { ProviderCatalogSource, ProviderQuotaSummary, ProviderRailItem, ProviderRailStatus } from './catalogTypes'
import { providerQuotaSummary } from './usageLimits'

// Provedor sem ordem definida vai para o fim, em ordem alfabética.
const UNORDERED_DISPLAY_ORDER = 1000
const BADGE_CODE_CHARS = 2

const RAIL_STATUS_LABELS: Record<ProviderRailStatus, string> = {
  get checking() { return t('providers.status.checking') },
  get connected() { return t('providers.status.connected') },
  get 'signed-out'() { return t('providers.status.signedOut') },
  get missing() { return t('providers.status.missing') },
  get 'limit-reached'() { return t('providers.status.limitReached') },
  get error() { return t('providers.status.error') },
}

function deriveBadgeCode(provider: Pick<ProviderCatalogSource, 'label' | 'id' | 'badgeCode'>): string {
  const explicit = provider.badgeCode?.trim()
  if (explicit) return explicit.slice(0, BADGE_CODE_CHARS).toUpperCase()
  const words = provider.label.trim().split(/\s+/).filter(Boolean)
  if (words.length >= 2) return `${words[0][0]}${words[1][0]}`.toUpperCase()
  return (words[0] ?? provider.id).slice(0, BADGE_CODE_CHARS).toUpperCase()
}

export function providerSourceFromStatus(provider: ProviderWithStatus): ProviderCatalogSource {
  return {
    id: provider.id,
    label: provider.label,
    installed: provider.installed,
    connectionStatus: provider.connectionStatus,
    statusDetail: provider.statusDetail ?? null,
    models: provider.models,
    freeModels: provider.freeModels ?? [],
    defaultModel: provider.defaultModel,
    tiers: provider.tiers,
    tierEfforts: provider.tierEfforts,
    modelGrouping: provider.modelGrouping,
    effort: provider.effort ?? null,
    supportsFreeWithoutLogin: Boolean(provider.authProbe?.freeWithoutLogin),
    installHint: provider.installHint ?? null,
    connectHint: provider.connectHint ?? null,
    badgeCode: provider.badgeCode ?? null,
    displayOrder: provider.displayOrder ?? null,
  }
}

function railStatus(provider: ProviderCatalogSource, checking: boolean, quota: ProviderQuotaSummary | null): ProviderRailStatus {
  if (checking) return 'checking'
  if (!provider.installed || provider.connectionStatus === 'missing') return 'missing'
  if (provider.connectionStatus === 'error') return 'error'
  if (provider.connectionStatus === 'signed-out' && !provider.supportsFreeWithoutLogin) return 'signed-out'
  if (quota?.limitedUntilLabel && !quota.usingCredits) return 'limit-reached'
  return 'connected'
}

function byDisplayOrder(a: ProviderCatalogSource, b: ProviderCatalogSource): number {
  const order = (a.displayOrder ?? UNORDERED_DISPLAY_ORDER) - (b.displayOrder ?? UNORDERED_DISPLAY_ORDER)
  return order !== 0 ? order : a.label.localeCompare(b.label)
}

export function buildProviderRailItems(params: {
  providers: readonly ProviderCatalogSource[]
  usageByProvider: Record<string, ProviderPlanUsage>
  activeLimits?: readonly UsageLimitEntry[]
  discovering: Record<string, boolean>
  checkingStatus: Record<string, boolean>
  activeProviderId: string | null | undefined
  nowMs: number
}): ProviderRailItem[] {
  const { providers, usageByProvider, activeLimits = [], discovering, checkingStatus, activeProviderId, nowMs } = params
  return [...providers].sort(byDisplayOrder).map((provider) => {
    const quota = providerQuotaSummary(provider.id, usageByProvider[provider.id], activeLimits, nowMs)
    const status = railStatus(provider, Boolean(checkingStatus[provider.id] || discovering[provider.id]), quota)
    return {
      id: provider.id,
      label: provider.label,
      badgeCode: deriveBadgeCode(provider),
      installed: provider.installed,
      status,
      statusLabel: RAIL_STATUS_LABELS[status],
      statusDetail: provider.statusDetail ?? null,
      quota,
      installHint: provider.installHint ?? null,
      connectHint: provider.connectHint ?? null,
      supportsFreeWithoutLogin: Boolean(provider.supportsFreeWithoutLogin),
      isActive: Boolean(activeProviderId && activeProviderId === provider.id),
    }
  })
}
