import { ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { fetchSettings, saveSetting } from '../settingsApi'

export interface PersistedSettingSpec {
  key: string
  initial: string
  // Devolve o valor a usar ou null para manter o atual quando o gravado é inválido.
  parse: (stored: string | undefined) => string | null
  readErrorKey: string
  saveErrorKey: string
}

// Configuração gravada como texto: lê ao montar, troca otimista e desfaz se a gravação falhar.
export function usePersistedSetting(spec: PersistedSettingSpec, apply?: (value: string) => void) {
  const { t } = useI18n()
  const value = ref(spec.initial)
  const error = ref<string | null>(null)

  function set(next: string): void {
    value.value = next
    apply?.(next)
  }

  async function load(): Promise<void> {
    try {
      const parsed = spec.parse((await fetchSettings())[spec.key])
      if (parsed !== null) set(parsed)
    } catch (cause) {
      error.value = t(spec.readErrorKey, { error: String(cause) })
    }
  }

  async function save(next: string): Promise<void> {
    const previous = value.value
    set(next)
    try {
      await saveSetting(spec.key, next)
      error.value = null
    } catch (cause) {
      set(previous)
      error.value = t(spec.saveErrorKey, { error: String(cause) })
    }
  }

  return { value, error, load, save }
}
