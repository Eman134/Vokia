import { ref } from 'vue'
import { defineStore } from 'pinia'
import type { ModelTier, ReasoningEffort } from '../team/teamApi'
import { resolvedTierEfforts } from '../providers/catalog/tierEffort'
import { MODEL_TIERS } from '../providers/setup/providerConfigDraft'
import { useActiveLlm } from '../providers/useActiveLlm'
import { useProviders } from '../providers/useProviders'

export const useOnboardingLlm = defineStore('onboardingLlm', () => {
  const defaultCli = ref('')
  const effortLevel = ref<ModelTier>('intermediate')
  const tierModels = ref<{ basic: string; intermediate: string; advanced: string }>({
    basic: '',
    intermediate: '',
    advanced: '',
  })
  const tierEfforts = ref<Record<ModelTier, ReasoningEffort | null>>({ basic: null, intermediate: null, advanced: null })
  const fallbackClis = ref<string[]>([])
  const initialized = ref(false)

  async function initFromSettings(connectedIds: string[]): Promise<void> {
    if (initialized.value) return
    const activeLlm = useActiveLlm()
    await activeLlm.load()
    if (activeLlm.active.cli) defaultCli.value = activeLlm.active.cli
    if (activeLlm.active.modelTier) effortLevel.value = activeLlm.active.modelTier
    // Sem provedor padrão obrigatório: só pré-seleciona se houver algum provedor já conectado.
    if (!defaultCli.value && connectedIds.length > 0) {
      defaultCli.value = connectedIds[0]
    }
    fallbackClis.value = activeLlm.fallback.chain.map(({ cli }) => cli).filter((cli) => cli !== defaultCli.value)
    initialized.value = true
  }

  function selectPrimary(cli: string): void {
    defaultCli.value = cli
    removeFallback(cli)
  }

  function addFallback(cli: string): void {
    if (cli === defaultCli.value || fallbackClis.value.includes(cli)) return
    fallbackClis.value = [...fallbackClis.value, cli]
  }

  function removeFallback(cli: string): void {
    fallbackClis.value = fallbackClis.value.filter((item) => item !== cli)
  }

  // Cadeia igual à salva não é regravada: gravar religaria a troca automática que a pessoa desligou em Configurações.
  async function persistFallback(): Promise<void> {
    const activeLlm = useActiveLlm()
    const saved = activeLlm.fallback.chain.map(({ cli }) => cli)
    if (!initialized.value || saved.join() === fallbackClis.value.join()) return
    await activeLlm.saveFallback({ ...activeLlm.fallback, enabled: true, chain: fallbackClis.value.map((cli) => ({ cli })) })
  }

  async function persist(): Promise<void> {
    if (defaultCli.value) {
      const providersStore = useProviders()
      const current = providersStore.providers.find((p) => p.id === defaultCli.value)
      if (current) {
        const nextTiers = {
          basic: tierModels.value.basic.trim() || current.tiers.basic,
          intermediate: tierModels.value.intermediate.trim() || current.tiers.intermediate,
          advanced: tierModels.value.advanced.trim() || current.tiers.advanced,
        }
        const chosen = Object.fromEntries(MODEL_TIERS.map((tier) => [tier, tierEfforts.value[tier] ?? undefined]))
        const nextEfforts = resolvedTierEfforts({ ...current, tiers: nextTiers, tierEfforts: chosen })
        const changed = MODEL_TIERS.some(
          (tier) => nextTiers[tier] !== current.tiers[tier] || nextEfforts[tier] !== current.tierEfforts?.[tier],
        )
        if (changed) await providersStore.save({ ...current, tiers: nextTiers, tierEfforts: nextEfforts })
      }
    }
    // O backup vem antes: gravar o principal emite `providers-changed`, que relê as duas configurações do banco.
    await persistFallback()
    if (defaultCli.value) {
      await useActiveLlm().saveActive({ cli: defaultCli.value, modelTier: effortLevel.value, model: null })
    }
  }

  return {
    defaultCli,
    effortLevel,
    tierModels,
    tierEfforts,
    fallbackClis,
    initialized,
    initFromSettings,
    selectPrimary,
    addFallback,
    removeFallback,
    persist,
  }
})
