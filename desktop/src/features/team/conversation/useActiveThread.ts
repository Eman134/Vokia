import { computed } from 'vue'
import { useFeed } from '../useFeed'
import { useThreads } from '../useThreads'

// Thread (e subthread) da tela aberta, com o que a barra de filtros por participante precisa saber.
export function useActiveThread() {
  const feed = useFeed()
  const threads = useThreads()

  const thread = computed(() => (feed.screen.kind === 'thread' ? threads.find(feed.screen.itemId) : undefined))
  const subthread = computed(() => {
    const screen = feed.screen
    if (screen.kind !== 'thread' || !screen.subItemId) return undefined
    return thread.value?.subthreads.find((sub) => sub.itemId === screen.subItemId)
  })
  const target = computed(() => subthread.value ?? thread.value)
  const rootId = computed(() => (feed.screen.kind === 'thread' ? feed.screen.itemId : undefined))
  const itemId = computed(() => (feed.screen.kind === 'thread' ? (feed.screen.subItemId ?? feed.screen.itemId) : undefined))
  const hasFilters = computed(
    () => feed.screen.kind === 'thread' && ((thread.value?.participants.length ?? 0) > 0 || (thread.value?.subthreads.length ?? 0) > 0),
  )
  const hasActiveFilter = computed(() => feed.screen.kind === 'thread' && (feed.screen.agent !== undefined || feed.screen.subItemId !== undefined))

  return { thread, subthread, target, rootId, itemId, hasFilters, hasActiveFilter }
}

export type ActiveThread = ReturnType<typeof useActiveThread>
