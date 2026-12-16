import type { ReasoningEffort } from '../../team/teamApi'
import type { CollapsedModelItem, ProviderCatalogSource } from './catalogTypes'

const DEFAULT_SUFFIX_SEPARATOR = '-'

function effectiveEffort(item: CollapsedModelItem, chosen: ReasoningEffort | null): ReasoningEffort | null {
  if (item.supportedEfforts.length === 0) return null
  return chosen && item.supportedEfforts.includes(chosen) ? chosen : item.defaultEffort
}

// O id gravado no agente: a variante descoberta para o esforço ou, em provedor de sufixo, base + separador + nível.
function modelFor(provider: ProviderCatalogSource, item: CollapsedModelItem, effort: ReasoningEffort | null): string {
  if (!effort) return item.baseModelId
  const discovered = item.variantModelByEffort[effort]
  if (discovered) return discovered
  if (provider.effort?.mode !== 'model-suffix') return item.baseModelId
  const separator = provider.effort.suffixSeparator ?? DEFAULT_SUFFIX_SEPARATOR
  return `${item.baseModelId}${separator}${provider.effort.valueMap?.[effort] ?? effort}`
}

export function resolveModelSelectionPayload(
  provider: ProviderCatalogSource,
  item: CollapsedModelItem,
  chosenEffort: ReasoningEffort | null,
): { cli: string; model: string; modelTier: null; reasoningEffort: ReasoningEffort | null } {
  const effort = effectiveEffort(item, chosenEffort)
  return { cli: provider.id, model: modelFor(provider, item, effort), modelTier: null, reasoningEffort: effort }
}
