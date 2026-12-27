import { computed, reactive, type ComputedRef } from 'vue'
import { listProviderCommands, type ProviderCommand } from './providersApi'

// Skills e comandos do projeto mudam em disco: passado o prazo, a lista em tela vale até a nova chegar.
const STALE_AFTER_MS = 5 * 60 * 1000

interface CommandList {
  commands: ProviderCommand[]
  loading: boolean
  error: string | null
  loadedAt: number
}

const lists = reactive(new Map<string, CommandList>())

export function useProviderCommands(target: ComputedRef<{ providerId: string; projectId: number | null } | null>) {
  const key = computed(() => (target.value ? `${target.value.providerId}:${target.value.projectId ?? ''}` : null))
  const list = computed(() => (key.value === null ? undefined : lists.get(key.value)))

  async function load(): Promise<void> {
    if (key.value === null || target.value === null) return
    const known = lists.get(key.value)
    const fresh = known !== undefined && known.error === null && Date.now() - known.loadedAt < STALE_AFTER_MS
    if (known?.loading || fresh) return
    const { providerId, projectId } = target.value
    const listKey = key.value
    lists.set(listKey, { commands: known?.commands ?? [], loading: true, error: null, loadedAt: known?.loadedAt ?? 0 })
    try {
      const commands = await listProviderCommands(providerId, projectId)
      lists.set(listKey, { commands, loading: false, error: null, loadedAt: Date.now() })
    } catch (error) {
      lists.set(listKey, { commands: known?.commands ?? [], loading: false, error: String(error), loadedAt: 0 })
    }
  }

  return {
    commands: computed(() => list.value?.commands ?? []),
    loading: computed(() => list.value !== undefined && list.value.loading && list.value.commands.length === 0),
    error: computed(() => list.value?.error ?? null),
    load,
  }
}
