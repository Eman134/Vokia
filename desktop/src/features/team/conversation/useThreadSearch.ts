import { computed, nextTick, ref, watch } from 'vue'
import { useFeed } from '../useFeed'
import { findMatchKeys } from './threadSearch'
import type { ConversationScroll } from './useConversationScroll'

const MAX_OLDER_PAGES_PER_SEARCH = 20

// Ctrl+F da conversa: acha mensagens da tela aberta, navega entre elas e puxa o histórico antigo quando o usuário pede.
export function useThreadSearch(scroll: ConversationScroll, scrollToMessage: (key: string) => Promise<void>) {
  const feed = useFeed()
  const open = ref(false)
  const query = ref('')
  const currentKey = ref<string | null>(null)
  const searchingOlder = ref(false)

  const matches = computed(() => (open.value ? findMatchKeys(feed.timeline, query.value) : []))
  const matchSet = computed(() => new Set(matches.value))
  const position = computed(() => (currentKey.value === null ? -1 : matches.value.indexOf(currentKey.value)))

  async function select(key: string | null): Promise<void> {
    currentKey.value = key
    if (key !== null) await scrollToMessage(key)
  }

  // Termo novo começa na ocorrência mais próxima do presente; histórico carregado depois mantém a atual.
  watch([query, matches], () => {
    if (currentKey.value === null || !matchSet.value.has(currentKey.value)) void select(matches.value.at(-1) ?? null)
  })
  watch(() => feed.screen, close)

  function step(direction: 1 | -1): void {
    const total = matches.value.length
    if (total === 0) return
    void select(matches.value[(Math.max(position.value, 0) + direction + total) % total])
  }

  async function searchOlder(): Promise<void> {
    if (searchingOlder.value) return
    searchingOlder.value = true
    const before = matches.value.length
    try {
      for (let page = 0; page < MAX_OLDER_PAGES_PER_SEARCH && feed.currentHistoryHasMore && matches.value.length === before; page++) {
        await scroll.loadOlder()
        await nextTick()
      }
    } finally {
      searchingOlder.value = false
    }
  }

  function show(): void {
    open.value = true
  }

  function close(): void {
    open.value = false
    query.value = ''
    currentKey.value = null
  }

  return { open, query, matches, matchSet, currentKey, position, searchingOlder, show, close, next: () => step(1), previous: () => step(-1), searchOlder }
}

export type ThreadSearch = ReturnType<typeof useThreadSearch>
