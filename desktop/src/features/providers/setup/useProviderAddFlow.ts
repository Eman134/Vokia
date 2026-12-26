import { computed, ref } from 'vue'
import { useI18n } from 'vue-i18n'
import type { InspectCliResult, ProviderConfig, TestProviderResult } from '../providersApi'
import { useProviders } from '../useProviders'
import { mergeIntoEmpty } from './providerConfigDraft'

const JSON_INDENT = 2

// Passo a passo do provedor novo: inspecionar a CLI, gerar ou colar a configuração, testar e salvar.
export function useProviderAddFlow(initial: string, onSaved: () => void) {
  const { t } = useI18n()
  const providers = useProviders()
  const cliName = ref(initial)
  const cliCommand = ref(initial)
  const inspectConfirmed = ref(false)
  const inspecting = ref(false)
  const inspectResult = ref<InspectCliResult | null>(null)
  const generatingPrompt = ref(false)
  const setupPrompt = ref('')
  const copiedPrompt = ref(false)
  const autoConfiguring = ref(false)
  const jsonInput = ref('')
  const jsonError = ref<string | null>(null)
  const draft = ref<ProviderConfig>(mergeIntoEmpty({}))
  const testResult = ref<TestProviderResult | null>(null)
  const testing = ref(false)
  const saving = ref(false)
  const error = ref<string | null>(null)

  const hasCli = computed(() => cliName.value.trim() !== '' && cliCommand.value.trim() !== '')
  const canInspect = computed(() => cliCommand.value.trim() !== '' && inspectConfirmed.value && !inspecting.value)
  const draftComplete = computed(() => draft.value.id.trim() !== '' && draft.value.defaultCommand.trim() !== '')
  const canTestAndSave = computed(() => draftComplete.value && !testing.value && !saving.value)

  async function guarded(flag: { value: boolean }, action: () => Promise<void>): Promise<void> {
    flag.value = true
    error.value = null
    try {
      await action()
    } catch (cause) {
      error.value = String(cause)
    } finally {
      flag.value = false
    }
  }

  const helpText = () => inspectResult.value?.helpText ?? ''

  async function inspect(): Promise<void> {
    if (!canInspect.value) return
    await guarded(inspecting, async () => {
      inspectResult.value = await providers.inspect(cliCommand.value.trim())
    })
  }

  async function buildPrompt(): Promise<void> {
    if (!hasCli.value) return
    copiedPrompt.value = false
    await guarded(generatingPrompt, async () => {
      setupPrompt.value = await providers.buildPrompt(cliName.value.trim(), cliCommand.value.trim(), helpText())
    })
  }

  async function copyPrompt(prompt = setupPrompt.value): Promise<void> {
    if (!prompt) return
    try {
      await navigator.clipboard.writeText(prompt)
      copiedPrompt.value = true
    } catch (cause) {
      error.value = t('providers.setup.copyError', { error: String(cause) })
    }
  }

  function applyConfig(config: Partial<ProviderConfig>): void {
    draft.value = mergeIntoEmpty(config)
    jsonInput.value = JSON.stringify(draft.value, null, JSON_INDENT)
    jsonError.value = null
  }

  async function autoConfigure(): Promise<void> {
    if (!hasCli.value) return
    await guarded(autoConfiguring, async () => {
      applyConfig(await providers.autoConfigure(cliName.value.trim(), cliCommand.value.trim(), helpText()))
    })
  }

  // JSON vazio mantém o rascunho dos campos; JSON presente precisa de id e comando para substituí-lo.
  function applyJson(): boolean {
    jsonError.value = null
    const raw = jsonInput.value.trim()
    if (!raw) return true
    try {
      const parsed = JSON.parse(raw) as Partial<ProviderConfig> | null
      if (!parsed || typeof parsed !== 'object' || !parsed.id || !parsed.defaultCommand) {
        jsonError.value = t('providers.setup.invalidJsonMissing')
        return false
      }
      applyConfig(parsed)
      return true
    } catch (cause) {
      jsonError.value = t('providers.setup.invalidJsonParse', { error: String(cause) })
      return false
    }
  }

  async function testAndSave(): Promise<void> {
    if (!applyJson() || !canTestAndSave.value) return
    testResult.value = null
    await guarded(testing, async () => {
      const result = await providers.testConfig(draft.value, draft.value.tiers.intermediate || draft.value.defaultModel || undefined)
      testResult.value = result
      if (result.ok) await saveDraft()
    })
  }

  async function saveDraft(): Promise<void> {
    await guarded(saving, async () => {
      await providers.save(draft.value)
      onSaved()
    })
  }

  async function saveWithoutTest(): Promise<void> {
    if (applyJson() && draftComplete.value) await saveDraft()
  }

  return {
    cliName, cliCommand, inspectConfirmed, inspecting, inspectResult, generatingPrompt, setupPrompt, copiedPrompt, autoConfiguring,
    jsonInput, jsonError, draft, testResult, testing, saving, error, hasCli, canInspect, canTestAndSave,
    inspect, buildPrompt, copyPrompt, autoConfigure, applyConfig, applyJson, testAndSave, saveWithoutTest,
  }
}

export type ProviderAddFlow = ReturnType<typeof useProviderAddFlow>
