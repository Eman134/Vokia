import type { ReasoningEffort, TierEfforts } from '../../team/teamApi'
import type { ProviderConfig } from '../providersApi'
import { MODEL_TIERS } from '../setup/providerConfigDraft'
import { bucketModels, type ModelBucket } from './modelBuckets'
import { defaultEffortOf, normalizeReasoningEffort, orderCanonicalEfforts, ruleEffortsForBaseModel, stripModelEffortSuffix } from './reasoningEffort'

export interface TierChoice {
  model: string
  effort: ReasoningEffort | null
}

function usesModelSuffix(provider: ProviderConfig): boolean {
  return provider.effort?.mode === 'model-suffix'
}

function bucketOf(provider: ProviderConfig, model: string): ModelBucket | undefined {
  return [...bucketModels(provider, model).values()].find((bucket) => bucket.rawVariants.includes(model.trim()))
}

// Com o esforço no nome do modelo, só valem as variantes que o provedor lista: as outras não existem na CLI.
export function tierEffortLevels(provider: ProviderConfig, model: string): ReasoningEffort[] {
  const bucket = bucketOf(provider, model)
  if (!bucket) return []
  return usesModelSuffix(provider)
    ? orderCanonicalEfforts(bucket.discoveredEfforts)
    : ruleEffortsForBaseModel(bucket.baseModelId, provider.effort)
}

export function tierEffortOf(provider: ProviderConfig, { model, effort }: TierChoice): ReasoningEffort | null {
  const levels = tierEffortLevels(provider, model)
  const current = effort ?? (usesModelSuffix(provider) ? stripModelEffortSuffix(model, provider.effort).effort : null)
  return current && levels.includes(current) ? current : defaultEffortOf(levels, provider.effort)
}

export function withTierEffort(provider: ProviderConfig, model: string, effort: ReasoningEffort): TierChoice {
  if (!usesModelSuffix(provider)) return { model, effort }
  return { model: bucketOf(provider, model)?.variantModelByEffort[effort] ?? model, effort: null }
}

// Grava o que o controle mostra: sem escolha, ou com uma que o modelo não aceita, fica o padrão exibido.
export function resolvedTierEfforts(provider: ProviderConfig): TierEfforts {
  const efforts: TierEfforts = {}
  for (const tier of MODEL_TIERS) {
    const stored = normalizeReasoningEffort(provider.tierEfforts?.[tier])
    const shown = usesModelSuffix(provider) ? null : tierEffortOf(provider, { model: provider.tiers[tier], effort: stored })
    // Sem níveis conhecidos para o modelo não há controle na tela: a escolha guardada continua valendo.
    const effort = shown ?? stored
    if (effort) efforts[tier] = effort
  }
  return efforts
}
