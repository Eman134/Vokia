import { ref, type Ref } from 'vue'
import type { ProviderEnvVarView } from '../providersApi'
import { useProviders } from '../useProviders'

export function useProviderEnv(providerId: Ref<string>) {
  const store = useProviders()
  const expanded = ref(false)
  const loading = ref(false)
  const saving = ref(false)
  const vars = ref<ProviderEnvVarView[]>([])
  const key = ref('')
  const value = ref('')
  const sensitive = ref(false)
  const error = ref<string | null>(null)

  async function load(): Promise<void> {
    loading.value = true
    error.value = null
    try {
      vars.value = await store.listEnv(providerId.value)
    } catch (cause) {
      error.value = String(cause)
    } finally {
      loading.value = false
    }
  }

  // Login e logout mexem nas variáveis do provedor (chave de API, por exemplo): a lista aberta precisa refletir isso.
  async function refreshIfOpen(): Promise<void> {
    if (expanded.value) await load()
  }

  async function toggle(): Promise<void> {
    expanded.value = !expanded.value
    await refreshIfOpen()
  }

  function applyPreset(presetKey: string, presetSensitive?: boolean): void {
    key.value = presetKey
    sensitive.value = Boolean(presetSensitive)
    value.value = ''
    error.value = null
  }

  async function save(): Promise<void> {
    if (!key.value.trim() || !value.value.trim()) return
    saving.value = true
    error.value = null
    try {
      await store.setEnv(providerId.value, key.value.trim(), value.value, sensitive.value)
      key.value = ''
      value.value = ''
      sensitive.value = false
      await load()
    } catch (cause) {
      error.value = String(cause)
    } finally {
      saving.value = false
    }
  }

  async function remove(target: string): Promise<void> {
    error.value = null
    try {
      await store.deleteEnv(providerId.value, target)
      await load()
    } catch (cause) {
      error.value = String(cause)
    }
  }

  return { expanded, loading, saving, vars, key, value, sensitive, error, toggle, refreshIfOpen, applyPreset, save, remove }
}

export type ProviderEnv = ReturnType<typeof useProviderEnv>
