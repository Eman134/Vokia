import type { ModelTiers, ReasoningEffort } from '../../team/teamApi'
import type { ProviderCatalogSource } from './catalogTypes'
import { stripModelEffortSuffix } from './reasoningEffort'

const FREE_SUFFIXES = [':free', '-free', '/free'] as const
const FREE_WORD = /\bfree\b/

type BucketSource = Pick<ProviderCatalogSource, 'models' | 'freeModels' | 'defaultModel' | 'tiers' | 'effort'>

export interface ModelBucket {
  baseModelId: string
  rawVariants: string[]
  variantModelByEffort: Partial<Record<ReasoningEffort, string>>
  discoveredEfforts: ReasoningEffort[]
  isFree: boolean
}

function isFreeModel(modelId: string, explicitFreeModels?: readonly string[]): boolean {
  if (explicitFreeModels?.includes(modelId)) return true
  const lower = modelId.toLowerCase()
  return FREE_SUFFIXES.some((suffix) => lower.endsWith(suffix)) || FREE_WORD.test(lower)
}

// Todos os ids que o seletor deve oferecer, sem repetir: a lista do provedor, os modelos de cada camada e o ativo.
function rawModelsOf(provider: BucketSource, activeModel: string | null): string[] {
  const candidates = [...provider.models, provider.tiers.advanced, provider.tiers.intermediate, provider.tiers.basic, provider.defaultModel, activeModel]
  return [...new Set(candidates.map((model) => model?.trim()).filter((model): model is string => Boolean(model)))]
}

// Variantes de esforço de um mesmo modelo viram uma linha só: o provedor declara sufixo ou existe outra variante da mesma base.
export function bucketModels(provider: BucketSource, activeModel: string | null): Map<string, ModelBucket> {
  const rawModels = rawModelsOf(provider, activeModel)
  const baseOf = (model: string) => stripModelEffortSuffix(model, provider.effort).baseModelId
  const buckets = new Map<string, ModelBucket>()
  for (const rawModel of rawModels) {
    const parsed = stripModelEffortSuffix(rawModel, provider.effort)
    const collapses =
      parsed.effort !== null &&
      (provider.effort?.mode === 'model-suffix' || rawModels.some((other) => other !== rawModel && baseOf(other) === parsed.baseModelId))
    const key = collapses ? parsed.baseModelId : rawModel
    const bucket = buckets.get(key) ?? { baseModelId: key, rawVariants: [], variantModelByEffort: {}, discoveredEfforts: [], isFree: false }
    buckets.set(key, bucket)
    bucket.rawVariants.push(rawModel)
    if (collapses && parsed.effort) {
      bucket.variantModelByEffort[parsed.effort] = rawModel
      if (!bucket.discoveredEfforts.includes(parsed.effort)) bucket.discoveredEfforts.push(parsed.effort)
    }
    if (isFreeModel(rawModel, provider.freeModels)) bucket.isFree = true
  }
  return buckets
}

export function tierKeysOf(variants: readonly string[], tiers: ModelTiers): ('basic' | 'intermediate' | 'advanced')[] {
  const set = new Set(variants)
  return (['basic', 'intermediate', 'advanced'] as const).filter((tier) => {
    const model = tiers[tier]?.trim()
    return Boolean(model) && set.has(model!)
  })
}
