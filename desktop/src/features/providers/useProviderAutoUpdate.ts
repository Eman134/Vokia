import { ref } from 'vue'
import {
  PROVIDER_AUTO_UPDATE_BLOCKED_SETTING_KEY,
  PROVIDER_AUTO_UPDATE_SETTING_KEY,
  fetchSettings,
  saveSetting,
} from '../settings/settingsApi'

function parseBlockedIds(stored: string | undefined): string[] {
  if (stored === undefined) return []
  try {
    const parsed: unknown = JSON.parse(stored)
    return Array.isArray(parsed) ? parsed.filter((id): id is string => typeof id === 'string') : []
  } catch {
    return []
  }
}

// Liga/desliga global do aviso de atualização e lista de provedores cuja instalação automática falhou.
export function useProviderAutoUpdate() {
  const enabled = ref(true)
  const blockedIds = ref<string[]>([])

  async function load(): Promise<void> {
    const settings = await fetchSettings()
    enabled.value = settings[PROVIDER_AUTO_UPDATE_SETTING_KEY] !== 'false'
    blockedIds.value = parseBlockedIds(settings[PROVIDER_AUTO_UPDATE_BLOCKED_SETTING_KEY])
  }

  async function persist(next: string[]): Promise<void> {
    blockedIds.value = next
    await saveSetting(PROVIDER_AUTO_UPDATE_BLOCKED_SETTING_KEY, JSON.stringify(next))
  }

  async function block(id: string): Promise<void> {
    if (!blockedIds.value.includes(id)) await persist([...blockedIds.value, id])
  }

  // Provedor já atualizado (por fora, no terminal) volta a ser avaliado nas próximas verificações.
  async function releaseUpToDate(upToDateIds: readonly string[]): Promise<void> {
    const remaining = blockedIds.value.filter((id) => !upToDateIds.includes(id))
    if (remaining.length !== blockedIds.value.length) await persist(remaining)
  }

  return { enabled, blockedIds, load, block, releaseUpToDate }
}
