import { computed, ref } from 'vue'
import type { ModelTier } from '../../team/teamApi'
import { useRoster } from '../../team/useRoster'
import { useUsage } from '../../usage/useUsage'
import {
  buildCollapsedModelSections,
  buildProviderRailItems,
  providerSourceFromStatus,
  type ProviderCatalogSource,
} from '../providerModelCatalog'
import { useProviders } from '../useProviders'

export interface PickerSelection {
  selectedProviderId: string | null
  selectedModel: string | null
  selectedModelTier: ModelTier | null
  allowedProviderIds: readonly string[] | null
}

// Sem a lista de provedores carregada, o catálogo cai nos presets do elenco, tratados como conectados.
function presetSource(preset: ReturnType<typeof useRoster>['presets'][number]): ProviderCatalogSource {
  return {
    id: preset.id,
    label: preset.label,
    installed: true,
    connectionStatus: 'connected',
    statusDetail: null,
    models: preset.models,
    freeModels: preset.freeModels ?? [],
    defaultModel: preset.defaultModel,
    tiers: preset.tiers,
    modelGrouping: preset.modelGrouping,
    effort: preset.effort ?? null,
    supportsFreeWithoutLogin: false,
    installHint: null,
    connectHint: null,
    badgeCode: preset.badgeCode ?? null,
    displayOrder: preset.displayOrder ?? null,
  }
}

// Catálogo do seletor: trilho de provedores, aba ativa e seções de modelos filtradas pela busca.
export function usePickerCatalog(selection: () => PickerSelection) {
  const providers = useProviders()
  const roster = useRoster()
  const usage = useUsage()
  const activeTab = ref('')
  const search = ref('')

  const sources = computed<ProviderCatalogSource[]>(() => {
    const allowed = selection().allowedProviderIds
    const list = providers.providers.length > 0 ? providers.providers.map(providerSourceFromStatus) : roster.presets.map(presetSource)
    return allowed ? list.filter((source) => allowed.includes(source.id)) : list
  })

  const railItems = computed(() =>
    buildProviderRailItems({
      providers: sources.value,
      usageByProvider: usage.providers,
      activeLimits: usage.activeLimits,
      discovering: providers.discovering,
      checkingStatus: providers.checkingStatus,
      activeProviderId: selection().selectedProviderId,
      nowMs: usage.now,
    }),
  )

  const source = computed(() => sources.value.find((item) => item.id === activeTab.value) ?? sources.value[0] ?? null)
  const rail = computed(() => railItems.value.find((item) => item.id === source.value?.id) ?? railItems.value[0] ?? null)

  // Modelo em uso no provedor aberto: o da faixa escolhida, o explícito ou o padrão do provedor.
  const currentModel = computed<string | null>(() => {
    const provider = source.value
    const { selectedProviderId, selectedModelTier, selectedModel } = selection()
    if (!provider || selectedProviderId !== provider.id) return null
    const tierModel = selectedModelTier ? provider.tiers[selectedModelTier]?.trim() : undefined
    return tierModel || selectedModel?.trim() || provider.defaultModel.trim() || null
  })

  const sections = computed(() => {
    const provider = source.value
    if (!provider) return []
    return buildCollapsedModelSections({
      provider,
      usage: usage.providers[provider.id],
      activeLimits: usage.activeLimits,
      activeProviderId: selection().selectedProviderId,
      activeModelId: currentModel.value,
      searchQuery: search.value,
      nowMs: usage.now,
    })
  })

  const selectableModels = computed(() => sections.value.flatMap((section) => section.models).filter((item) => item.selectable))

  // Provedor ausente, com erro ou sem login (quando não há modo grátis) mostra a ação no lugar da lista.
  const needsAction = computed(() => {
    const item = rail.value
    if (!item) return false
    return item.status === 'missing' || item.status === 'error' || (item.status === 'signed-out' && !item.supportsFreeWithoutLogin)
  })

  const showsFreeUpgrade = computed(() => {
    const item = rail.value
    return Boolean(item && source.value && item.installed && item.supportsFreeWithoutLogin && source.value.connectionStatus === 'signed-out' && !needsAction.value)
  })

  const refreshing = computed(
    () => Object.values(providers.discovering).some(Boolean) || Object.values(providers.checkingStatus).some(Boolean) || usage.refreshing,
  )

  function initialTab(): string {
    const items = railItems.value
    const preferred = selection().selectedProviderId
    if (preferred && items.some((item) => item.id === preferred)) return preferred
    return (items.find((item) => item.status === 'connected') ?? items[0])?.id ?? ''
  }

  return { activeTab, search, source, rail, railItems, currentModel, sections, selectableModels, needsAction, showsFreeUpgrade, refreshing, initialTab }
}

export type PickerCatalog = ReturnType<typeof usePickerCatalog>
