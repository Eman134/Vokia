import { computed, ref, type Ref } from 'vue'
import { loadHistoryPage } from '../../projects/projectsApi'
import { useProjects } from '../../projects/useProjects'
import { useBacklog } from '../../backlog/useBacklog'
import type { ConversationScreen, FeedEntry } from '../timeline'
import { historyScopeFor, mergeHistoryPage } from './historyScope'

const INITIAL_HISTORY_PAGE_SIZE = 30
const OLDER_HISTORY_PAGE_SIZE = 40

interface HistoryPageState {
  nextBeforeId: number | null
  hasMore: boolean
  loading: boolean
  loaded: boolean
}

const EMPTY_PAGE: HistoryPageState = { nextBeforeId: null, hasMore: false, loading: false, loaded: false }

// Paginação do histórico do banco por tela: primeira página ao abrir e páginas mais antigas sob demanda.
export function useFeedHistory(feed: Ref<FeedEntry[]>, screen: Ref<ConversationScreen>) {
  const projects = useProjects()
  const pages = ref<Record<string, HistoryPageState>>({})

  function setPage(key: string, state: HistoryPageState): void {
    pages.value = { ...pages.value, [key]: state }
  }

  async function fetchPage(target: ConversationScreen, beforeId: number | null): Promise<void> {
    const projectId = projects.selected?.id
    const scope = historyScopeFor(target)
    if (projectId === undefined || scope === null) return
    const previous = pages.value[scope.key] ?? EMPTY_PAGE
    if (previous.loading) return
    setPage(scope.key, { ...previous, loading: true })
    try {
      const page = await loadHistoryPage(projectId, {
        scopeKind: scope.scopeKind,
        channelId: scope.channelId,
        itemId: scope.itemId,
        agent: scope.agent,
        beforeId,
        limit: beforeId === null ? INITIAL_HISTORY_PAGE_SIZE : OLDER_HISTORY_PAGE_SIZE,
      })
      if (projects.selected?.id !== projectId) return
      const merged = mergeHistoryPage(feed.value, page.events as FeedEntry[])
      if (merged !== null) feed.value = merged
      setPage(scope.key, { nextBeforeId: page.nextBeforeId, hasMore: page.hasMore, loading: false, loaded: true })
    } catch {
      // Falha de rede ou de banco: a tela fica com o que já tinha e o botão de mais antigas pode tentar de novo.
      if (projects.selected?.id === projectId) setPage(scope.key, { ...previous, loading: false })
    }
  }

  async function ensureLoaded(target: ConversationScreen): Promise<void> {
    if (target.kind === 'triage') {
      await Promise.all([...useBacklog().triagingIds].map((itemId) => ensureLoaded({ kind: 'thread', itemId })))
      return
    }
    const scope = historyScopeFor(target)
    if (scope === null) return
    const state = pages.value[scope.key]
    if (state?.loaded || state?.loading) return
    await fetchPage(target, null)
  }

  function ensureThreadHistory(itemId: string): Promise<void> {
    return ensureLoaded({ kind: 'thread', itemId })
  }

  async function loadOlder(): Promise<void> {
    const scope = historyScopeFor(screen.value)
    const state = scope ? pages.value[scope.key] : undefined
    if (!state || !state.hasMore || state.loading || state.nextBeforeId === null) return
    await fetchPage(screen.value, state.nextBeforeId)
  }

  function reset(): void {
    pages.value = {}
  }

  const current = computed(() => {
    const scope = historyScopeFor(screen.value)
    return scope ? (pages.value[scope.key] ?? null) : null
  })
  const hasMore = computed(() => current.value?.hasMore ?? false)
  const loading = computed(() => current.value?.loading ?? false)

  return { ensureLoaded, ensureThreadHistory, loadOlder, reset, hasMore, loading }
}
