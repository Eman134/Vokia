import { ref } from 'vue'
import { defineStore } from 'pinia'
import type { ModelTier } from '../team/teamApi'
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
  const fallbackCli = ref('')
  const initialized = ref(false)

  async function initFromSettings(connectedIds: string[]): Promise<void> {
    if (initialized.value) return
    const activeLlm = useActiveLlm()
    await activeLlm.load()
    if (activeLlm.active.cli) defaultCli.value = activeLlm.active.cli
    if (activeLlm.active.modelTier) effortLevel.value = activeLlm.active.modelTier
    const [backup] = activeLlm.fallback.chain
    if (backup) fallbackCli.value = backup.cli
    // Sem provedor padrão obrigatório: só pré-seleciona se houver algum provedor já conectado.
    if (!defaultCli.value && connectedIds.length > 0) {
      defaultCli.value = connectedIds[0]
    }
    initialized.value = true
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
        if (
          nextTiers.basic !== current.tiers.basic ||
          nextTiers.intermediate !== current.tiers.intermediate ||
          nextTiers.advanced !== current.tiers.advanced
        ) {
          await providersStore.save({ ...current, tiers: nextTiers })
        }
      }
    }
    // O backup vem antes: gravar o principal emite `providers-changed`, que relê as duas configurações do banco.
    const activeLlm = useActiveLlm()
    if (fallbackCli.value) {
      await activeLlm.saveFallback({ ...activeLlm.fallback, enabled: true, chain: [{ cli: fallbackCli.value }] })
    }
    if (defaultCli.value) {
      await activeLlm.saveActive({ cli: defaultCli.value, modelTier: effortLevel.value, model: null })
    }
  }

  return { defaultCli, effortLevel, tierModels, fallbackCli, initialized, initFromSettings, persist }
})
