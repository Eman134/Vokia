import { t } from '../../../i18n'
import type { ReasoningEffort, ReasoningEffortSpec } from '../../team/teamApi'

const EFFORT_VALUES: readonly ReasoningEffort[] = ['low', 'medium', 'high', 'xhigh', 'max']
// O seletor de esforço só ordena os níveis que todo provedor entende; xhigh aparece só quando a regra o cita.
const CANONICAL_EFFORT_ORDER: readonly ReasoningEffort[] = ['low', 'medium', 'high', 'max']
const MAXIMUM_ALIAS = 'maximum'
const PREFERRED_DEFAULT_EFFORT: ReasoningEffort = 'medium'
const FALLBACK_SUFFIX_SEPARATORS = ['/', '-'] as const

export const EFFORT_LABELS: Record<ReasoningEffort, string> = {
  get low() { return t('providers.effort.low') },
  get medium() { return t('providers.effort.medium') },
  get high() { return t('providers.effort.high') },
  get xhigh() { return t('providers.effort.xhigh') },
  get max() { return t('providers.effort.max') },
}

export function normalizeReasoningEffort(raw?: string | null): ReasoningEffort | null {
  if (!raw) return null
  const lower = raw.trim().toLowerCase()
  if (lower === MAXIMUM_ALIAS) return 'max'
  return (EFFORT_VALUES as readonly string[]).includes(lower) ? (lower as ReasoningEffort) : null
}

export function orderCanonicalEfforts(levels: readonly (string | null | undefined)[]): ReasoningEffort[] {
  const found = new Set(levels.map(normalizeReasoningEffort).filter((level): level is ReasoningEffort => level !== null))
  return CANONICAL_EFFORT_ORDER.filter((level) => found.has(level))
}

export function defaultEffortOf(supported: readonly ReasoningEffort[], spec: ReasoningEffortSpec | null | undefined): ReasoningEffort | null {
  if (supported.length === 0) return null
  const declared = normalizeReasoningEffort(spec?.defaultLevel)
  if (declared && supported.includes(declared)) return declared
  return supported.includes(PREFERRED_DEFAULT_EFFORT) ? PREFERRED_DEFAULT_EFFORT : supported[0]
}

// Níveis de esforço que o provedor declara para o modelo: regra por padrão no nome ou, se valer para todos, os gerais.
export function ruleEffortsForBaseModel(baseModelId: string, spec: ReasoningEffortSpec | null | undefined): ReasoningEffort[] {
  if (!spec) return []
  const lower = baseModelId.toLowerCase()
  const rule = (spec.modelRules ?? []).find((candidate) => {
    const pattern = candidate.pattern.trim().toLowerCase()
    return pattern !== '' && lower.includes(pattern)
  })
  if (rule) return orderCanonicalEfforts(rule.levels)
  return spec.applyToAllModels ? orderCanonicalEfforts(spec.levels) : []
}

// Modelos como "gpt-5-high" são o mesmo modelo com outro esforço: separa a base do sufixo de esforço.
export function stripModelEffortSuffix(
  modelId: string,
  spec?: ReasoningEffortSpec | null,
): { baseModelId: string; effort: ReasoningEffort | null; separator: string | null } {
  const separators = [...new Set([...(spec?.suffixSeparator ? [spec.suffixSeparator] : []), ...FALLBACK_SUFFIX_SEPARATORS])]
  for (const separator of separators) {
    const index = modelId.lastIndexOf(separator)
    if (index <= 0 || index === modelId.length - 1) continue
    const effort = normalizeReasoningEffort(modelId.slice(index + separator.length))
    if (effort) return { baseModelId: modelId.slice(0, index), effort, separator }
  }
  return { baseModelId: modelId, effort: null, separator: null }
}
