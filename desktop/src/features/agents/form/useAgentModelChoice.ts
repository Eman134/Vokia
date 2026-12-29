import { computed, ref, watch } from 'vue'
import { defaultEffortOf, ruleEffortsForBaseModel } from '../../providers/catalog/reasoningEffort'
import type { ModelSelectionPayload } from '../../providers/ProviderModelPickerModal.vue'
import { EFFORT_LABELS, normalizeReasoningEffort } from '../../providers/providerModelCatalog'
import { useProviders } from '../../providers/useProviders'
import { hasToolTransport, toolTransportOf } from '../../team/presetTransport'
import { DEFAULT_MODEL_TIER, type AgentProfile, type CliPreset, type LlmTarget, type ModelTier, type ReasoningEffort } from '../../team/teamApi'
import { useRoster } from '../../team/useRoster'

export type ModelMode = 'tier' | 'custom'

// Provedor, modelo e esforço do agente; trocar de provedor zera o que só valia para o anterior.
export function useAgentModelChoice(agent: AgentProfile | undefined) {
  const roster = useRoster()
  const providers = useProviders()
  const isBuiltin = agent?.builtin ?? false

  const followDefaultLlm = ref(agent?.followDefaultLlm ?? true)
  const cli = ref(agent?.cli ?? '')
  const modelMode = ref<ModelMode>(agent && agent.modelTier == null ? 'custom' : 'tier')
  const modelTier = ref<ModelTier>(agent?.modelTier ?? DEFAULT_MODEL_TIER)
  const model = ref(agent?.model ?? '')
  const reasoningEffort = ref<ReasoningEffort | null>(normalizeReasoningEffort(agent?.reasoningEffort))
  const economyModel = ref<LlmTarget | null>(agent?.economyModel ?? null)
  const command = ref(agent?.command ?? '')
  const discoveredModels = ref<string[]>([])
  const discoverError = ref<string | null>(null)
  const pickerOpen = ref(false)
  const economyPickerOpen = ref(false)

  const preset = computed(() => roster.presets.find((candidate) => candidate.id === cli.value))
  const compatiblePresets = computed<CliPreset[]>(() => (isBuiltin ? roster.presets.filter(hasToolTransport) : roster.presets))
  const cliOptions = computed(() => compatiblePresets.value.map((candidate) => ({ label: candidate.label, value: candidate.id })))
  const pickerProviderIds = computed(() => (isBuiltin ? cliOptions.value.map((option) => option.value) : null))
  const supportsPerCommandPermissions = computed(() => toolTransportOf(preset.value) === 'mcp-native')
  const discovering = computed(() => Boolean(providers.discovering[cli.value]))
  const modelOptions = computed(() => [...new Set([...(preset.value?.models ?? []), ...discoveredModels.value])])

  const resolvedTierModel = computed(() => preset.value?.tiers?.[modelTier.value]?.trim() || preset.value?.defaultModel || '')
  const effectiveModel = computed(() => (modelMode.value === 'tier' ? resolvedTierModel.value : model.value.trim()))
  const selectedTier = computed(() => (followDefaultLlm.value || modelMode.value === 'tier' ? modelTier.value : null))

  const provider = computed(() => providers.providers.find((candidate) => candidate.id === cli.value))
  const effortSpec = computed(() => provider.value?.effort ?? preset.value?.effort ?? null)
  const supportedEfforts = computed(() => ruleEffortsForBaseModel(effectiveModel.value, effortSpec.value))
  const effortOptions = computed(() => supportedEfforts.value.map((value) => ({ label: EFFORT_LABELS[value], value })))
  // O esforço salvo pode não valer para o modelo atual: mostra o padrão do nível, o do provedor ou o primeiro disponível.
  const effortValue = computed<string>({
    get: () => {
      const supported = supportedEfforts.value
      if (reasoningEffort.value && supported.includes(reasoningEffort.value)) return reasoningEffort.value
      const tierEffort = selectedTier.value ? normalizeReasoningEffort(provider.value?.tierEfforts?.[selectedTier.value]) : null
      if (tierEffort && supported.includes(tierEffort)) return tierEffort
      return defaultEffortOf(supported, effortSpec.value) ?? ''
    },
    set: (value) => {
      reasoningEffort.value = normalizeReasoningEffort(value)
    },
  })
  const effectiveEffort = computed(() => (supportedEfforts.value.length > 0 ? reasoningEffort.value : null))

  // O seletor de modelos já traz modelo e esforço do provedor escolhido: não se deve zerá-los como numa troca manual.
  let keepChoiceOnCliChange = false

  watch(cli, () => {
    discoveredModels.value = []
    discoverError.value = null
    if (keepChoiceOnCliChange) {
      keepChoiceOnCliChange = false
      return
    }
    model.value = preset.value?.defaultModel ?? ''
    command.value = ''
    reasoningEffort.value = null
  })

  function applyPickerSelection(payload: ModelSelectionPayload): void {
    if (payload.cli !== cli.value) {
      keepChoiceOnCliChange = true
      cli.value = payload.cli
      command.value = ''
    }
    modelMode.value = 'custom'
    model.value = payload.model
    reasoningEffort.value = payload.reasoningEffort
    pickerOpen.value = false
  }

  function applyEconomyPickerSelection(payload: ModelSelectionPayload): void {
    economyModel.value = {
      cli: payload.cli,
      modelTier: null,
      model: payload.model,
      reasoningEffort: payload.reasoningEffort,
    }
    economyPickerOpen.value = false
  }

  function clearEconomyModel(): void {
    economyModel.value = null
  }

  async function refreshModels(): Promise<void> {
    if (!cli.value || discovering.value) return
    discoverError.value = null
    try {
      const result = await providers.discover(cli.value)
      discoveredModels.value = result.models
      if (result.warning) discoverError.value = result.warning
    } catch (cause) {
      discoverError.value = String(cause)
    }
  }

  return {
    isBuiltin,
    followDefaultLlm,
    cli,
    modelMode,
    modelTier,
    model,
    reasoningEffort,
    economyModel,
    command,
    discoverError,
    pickerOpen,
    economyPickerOpen,
    preset,
    compatiblePresets,
    cliOptions,
    pickerProviderIds,
    supportsPerCommandPermissions,
    discovering,
    modelOptions,
    resolvedTierModel,
    effectiveModel,
    selectedTier,
    effortOptions,
    effortValue,
    effectiveEffort,
    applyPickerSelection,
    applyEconomyPickerSelection,
    clearEconomyModel,
    refreshModels,
  }
}

export type AgentModelChoice = ReturnType<typeof useAgentModelChoice>
