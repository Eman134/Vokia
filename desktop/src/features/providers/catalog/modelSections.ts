import { t } from '../../../i18n'
import type { ProviderPlanUsage, UsageLimitEntry } from '../../team/events'
import type { ModelTier, ReasoningEffort } from '../../team/teamApi'
import type { CatalogModelSection, CollapsedModelItem, ProviderCatalogSource } from './catalogTypes'
import { bucketModels, tierKeysOf, type ModelBucket } from './modelBuckets'
import { defaultEffortOf, normalizeReasoningEffort, orderCanonicalEfforts, ruleEffortsForBaseModel, stripModelEffortSuffix } from './reasoningEffort'
import { modelLimitBadge } from './usageLimits'

const PREFIX_GROUPING = 'by-prefix-free-first'
const SERVICE_SEPARATOR = '/'
// "Go" é o nome do plano próprio do provedor (ex.: OpenCode Go), igual em qualquer idioma.
const OWN_PLAN_SUFFIX = 'Go'

const TIER_BADGE_LABELS: Record<ModelTier, string> = {
  get basic() { return t('providers.tierBasic') },
  get intermediate() { return t('providers.tierIntermediate') },
  get advanced() { return t('providers.tierAdvanced') },
}

const KNOWN_SERVICE_LABELS: Record<string, string> = {
  openai: 'OpenAI',
  anthropic: 'Anthropic',
  google: 'Google',
  deepseek: 'DeepSeek',
  xai: 'xAI',
  meta: 'Meta',
  mistral: 'Mistral',
  qwen: 'Qwen',
  zai: 'Z.AI',
  moonshot: 'Moonshot',
  openrouter: 'OpenRouter',
}

interface SectionQuery {
  provider: ProviderCatalogSource
  usage?: ProviderPlanUsage
  activeLimits?: readonly UsageLimitEntry[]
  activeProviderId: string | null | undefined
  activeModelId: string | null | undefined
  searchQuery: string
  nowMs: number
}

interface GroupLabels {
  free: string
  other: string
  ownPlan: string
}

function groupLabelsOf(provider: ProviderCatalogSource): GroupLabels {
  return { free: t('providers.freeGroup', { label: provider.label }), other: t('providers.otherModels'), ownPlan: `${provider.label} ${OWN_PLAN_SUFFIX}` }
}

function serviceLabel(prefix: string, provider: ProviderCatalogSource, labels: GroupLabels): string {
  const lower = prefix.trim().toLowerCase()
  if (lower === provider.id.toLowerCase()) return labels.ownPlan
  return KNOWN_SERVICE_LABELS[lower] ?? lower.charAt(0).toUpperCase() + lower.slice(1)
}

// Agrupando por prefixo, "servico/modelo" cai no grupo do serviço e o grátis tem grupo próprio.
function subGroupOf(bucket: ModelBucket, provider: ProviderCatalogSource, labels: GroupLabels): string {
  if (bucket.isFree) return labels.free
  const slash = bucket.baseModelId.indexOf(SERVICE_SEPARATOR)
  return slash > 0 ? serviceLabel(bucket.baseModelId.slice(0, slash), provider, labels) : labels.other
}

// Esforço que a pessoa definiu para o nível que usa este modelo.
function tierEffortOf(tiers: readonly ModelTier[], supported: readonly ReasoningEffort[], provider: ProviderCatalogSource): ReasoningEffort | null {
  const configured = tiers.map((tier) => normalizeReasoningEffort(provider.tierEfforts?.[tier]))
  return configured.find((effort) => effort !== null && supported.includes(effort)) ?? null
}

class SectionBuilder {
  private readonly provider: ProviderCatalogSource
  private readonly grouped: boolean
  private readonly labels: GroupLabels
  private readonly activeModelId: string | null
  private readonly activeBase: string | null

  constructor(private readonly query: SectionQuery) {
    this.provider = query.provider
    this.grouped = query.provider.modelGrouping === PREFIX_GROUPING
    this.labels = groupLabelsOf(query.provider)
    const isActiveProvider = Boolean(query.activeProviderId && query.activeProviderId === query.provider.id)
    this.activeModelId = isActiveProvider ? (query.activeModelId ?? null) : null
    this.activeBase = this.activeModelId ? stripModelEffortSuffix(this.activeModelId, query.provider.effort).baseModelId : null
  }

  sections(): CatalogModelSection[] {
    const search = this.query.searchQuery.trim().toLowerCase()
    const items = [...bucketModels(this.provider, this.activeModelId).values()]
      .map((bucket) => this.itemOf(bucket))
      .filter((item) => !search || this.haystackOf(item).includes(search))
    return this.grouped ? this.groupedSections(items) : this.flatSection(items)
  }

  private haystackOf(item: CollapsedModelItem): string {
    return `${item.baseModelId} ${item.displayName} ${item.subGroup ?? ''} ${this.provider.label}`.toLowerCase()
  }

  private isActive(bucket: ModelBucket): boolean {
    const active = this.activeModelId
    if (active === null) return false
    return active === bucket.baseModelId || bucket.rawVariants.includes(active) || this.activeBase === bucket.baseModelId
  }

  private itemOf(bucket: ModelBucket): CollapsedModelItem {
    const provider = this.provider
    const supportedEfforts = orderCanonicalEfforts([...ruleEffortsForBaseModel(bucket.baseModelId, provider.effort), ...bucket.discoveredEfforts])
    const tiers = tierKeysOf(bucket.rawVariants, provider.tiers)
    const tierEffort = tierEffortOf(tiers, supportedEfforts, provider)
    const slash = bucket.baseModelId.indexOf(SERVICE_SEPARATOR)
    return {
      providerId: provider.id,
      providerLabel: provider.label,
      baseModelId: bucket.baseModelId,
      displayName: this.grouped && slash >= 0 ? bucket.baseModelId.slice(slash + 1) : bucket.baseModelId,
      installed: provider.installed,
      selectable: provider.installed,
      isFree: bucket.isFree,
      tierLabels: tiers.map((tier) => TIER_BADGE_LABELS[tier]),
      supportedEfforts,
      defaultEffort: tierEffort ?? defaultEffortOf(supportedEfforts, provider.effort),
      tierEffort,
      variantModelByEffort: bucket.variantModelByEffort,
      subGroup: this.grouped ? subGroupOf(bucket, provider, this.labels) : null,
      limitBadge: modelLimitBadge({
        providerId: provider.id,
        baseModelId: bucket.baseModelId,
        rawVariants: bucket.rawVariants,
        usage: this.query.usage,
        activeLimits: this.query.activeLimits ?? [],
        nowMs: this.query.nowMs,
      }),
      isActive: this.isActive(bucket),
    }
  }

  // Sem agrupamento: uma seção só, com os grátis primeiro e o resto na ordem do provedor.
  private flatSection(items: CollapsedModelItem[]): CatalogModelSection[] {
    if (items.length === 0) return []
    const models = [...items].sort((a, b) => Number(b.isFree) - Number(a.isFree))
    return [{ id: `${this.provider.id}:all`, label: null, isFreeSection: false, models }]
  }

  // Grátis sempre primeiro, depois o plano próprio do provedor, os serviços em ordem alfabética e "outros" no fim.
  private rank(label: string): number {
    if (label === this.labels.free) return 0
    if (label === this.labels.ownPlan) return 1
    return label === this.labels.other ? 3 : 2
  }

  private groupedSections(items: CollapsedModelItem[]): CatalogModelSection[] {
    const byLabel = new Map<string, CollapsedModelItem[]>()
    for (const item of items) {
      const label = item.subGroup ?? this.labels.other
      byLabel.set(label, [...(byLabel.get(label) ?? []), item])
    }
    return [...byLabel.keys()]
      .sort((a, b) => this.rank(a) - this.rank(b) || a.localeCompare(b))
      .map((label) => ({ id: `${this.provider.id}:${label}`, label, isFreeSection: label === this.labels.free, models: byLabel.get(label) ?? [] }))
  }
}

export function buildCollapsedModelSections(query: SectionQuery): CatalogModelSection[] {
  return new SectionBuilder(query).sections()
}
