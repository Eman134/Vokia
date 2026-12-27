import type { ModelGroupingMode, ReasoningEffort, ReasoningEffortSpec, ModelTiers, TierEfforts } from '../../team/teamApi'
import type { UsageTone } from '../../usage/usagePlans'
import type { ProviderConnectionStatus } from '../providersApi'

export type ProviderRailStatus = 'checking' | 'connected' | 'signed-out' | 'missing' | 'limit-reached' | 'error'

export interface ProviderCatalogSource {
  id: string
  label: string
  installed: boolean
  connectionStatus?: ProviderConnectionStatus
  statusDetail?: string | null
  models: readonly string[]
  freeModels?: readonly string[]
  defaultModel: string
  tiers: ModelTiers
  tierEfforts?: TierEfforts
  modelGrouping?: ModelGroupingMode
  effort?: ReasoningEffortSpec | null
  supportsFreeWithoutLogin?: boolean
  installHint?: string | null
  connectHint?: string | null
  badgeCode?: string | null
  displayOrder?: number | null
}

export interface ProviderQuotaSummary {
  usedPercent: number
  remainingPercent: number
  usingCredits: boolean
  limitedUntilLabel: string | null
  tone: UsageTone | 'accent'
}

export interface ProviderRailItem {
  id: string
  label: string
  badgeCode: string
  installed: boolean
  status: ProviderRailStatus
  statusLabel: string
  statusDetail: string | null
  quota: ProviderQuotaSummary | null
  installHint: string | null
  connectHint: string | null
  supportsFreeWithoutLogin: boolean
  isActive: boolean
}

export interface ModelLimitBadge {
  kind: 'limit' | 'credits'
  label: string
}

export interface CollapsedModelItem {
  providerId: string
  providerLabel: string
  baseModelId: string
  displayName: string
  installed: boolean
  selectable: boolean
  isFree: boolean
  tierLabels: string[]
  supportedEfforts: ReasoningEffort[]
  defaultEffort: ReasoningEffort | null
  tierEffort: ReasoningEffort | null
  variantModelByEffort: Partial<Record<ReasoningEffort, string>>
  subGroup: string | null
  limitBadge: ModelLimitBadge | null
  isActive: boolean
}

export interface CatalogModelSection {
  id: string
  label: string | null
  isFreeSection: boolean
  models: CollapsedModelItem[]
}
