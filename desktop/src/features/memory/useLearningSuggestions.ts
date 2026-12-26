import { computed, ref, watch } from 'vue'
import { defineStore } from 'pinia'
import { useProjects } from '../projects/useProjects'
import { onEvent } from '../team/eventRegistry'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import { t } from '../../i18n'
import { VOKIA_EVENT, type VokiaEvent } from '../team/events'
import { useMoments } from '../balloon/useMoments'
import { useNavigation } from '../../shell/useNavigation'
import {
  applyLearningSuggestion,
  dismissLearningSuggestion,
  forgetProjectMemory,
  listLearningSuggestions,
  listProjectMemories,
  runMemoryReview,
  saveProjectMemory,
  type LearningSuggestion,
  type MemoryCategory,
  type ProjectMemory,
  type ReviewOutcome,
  type SkillScope,
} from './learningApi'

export const useLearningSuggestions = defineStore('learningSuggestions', () => {
  const projects = useProjects()
  const suggestions = ref<LearningSuggestion[]>([])
  const memories = ref<ProjectMemory[]>([])
  const loading = ref(false)
  const reviewing = ref(false)
  const error = ref<string | null>(null)
  const busyIds = ref<Set<string>>(new Set())
  const snoozedIds = ref<Set<string>>(new Set())
  const activeProjectId = ref<number | undefined>(undefined)
  const agentFilter = ref<string | null>(null)
  const searchQuery = ref('')
  const categoryFilter = ref<MemoryCategory | null>(null)
  const adding = ref(false)
  let unlisten: UnlistenFn | null = null

  function setAgentFilter(agentId: string | null): void {
    agentFilter.value = agentId
  }

  function snooze(id: string): void {
    const next = new Set(snoozedIds.value)
    next.add(id)
    snoozedIds.value = next
  }

  function clearFilters(): void {
    agentFilter.value = null
    searchQuery.value = ''
    categoryFilter.value = null
  }

  const pendingSuggestions = computed(() =>
    suggestions.value.filter((item) => item.status === 'pending'),
  )
  const pendingCount = computed(() => pendingSuggestions.value.length)
  const filteredMemorySuggestions = computed(() =>
    pendingSuggestions.value.filter(
      (item) => item.kind === 'memory' && matchesFilters(item.content, item.sourceAgent, item.category),
    ),
  )
  const pendingMemorySuggestions = computed(() =>
    filteredMemorySuggestions.value.filter((item) => item.operation !== 'forget'),
  )
  const pendingCleanupSuggestions = computed(() =>
    filteredMemorySuggestions.value.filter((item) => item.operation === 'forget'),
  )
  const visibleMemories = computed(() =>
    memories.value.filter((mem) => matchesFilters(mem.fact, mem.author, mem.category)),
  )
  const pendingMemoryCount = computed(
    () => pendingSuggestions.value.filter((item) => item.kind === 'memory').length,
  )
  const pendingSkillCount = computed(
    () => pendingSuggestions.value.filter((item) => item.kind === 'skill').length,
  )

  function matchesFilters(text: string, agent: string | undefined, category: MemoryCategory | undefined): boolean {
    if (agentFilter.value !== null && agent !== agentFilter.value) return false
    if (categoryFilter.value !== null && category !== categoryFilter.value) return false
    const query = searchQuery.value.trim().toLowerCase()
    return query === '' || text.toLowerCase().includes(query)
  }

  let loadSeq = 0
  let bindingPromise: Promise<void> | null = null
  let disposed = false

  async function load(projectId?: number): Promise<void> {
    const seq = ++loadSeq
    activeProjectId.value = projectId
    loading.value = true
    error.value = null
    try {
      const [sugList, memList] = await Promise.all([
        listLearningSuggestions(projectId, 'pending'),
        projectId !== undefined ? listProjectMemories(projectId) : Promise.resolve([]),
      ])
      if (seq !== loadSeq || activeProjectId.value !== projectId) return
      suggestions.value = sugList
      memories.value = memList
    } catch (err) {
      if (seq !== loadSeq || activeProjectId.value !== projectId) return
      error.value = t('memory.suggestions.loadError', { error: String(err) })
    } finally {
      if (seq === loadSeq) {
        loading.value = false
      }
    }
  }

  async function apply(id: string, scope?: SkillScope): Promise<boolean> {
    const nextBusy = new Set(busyIds.value)
    nextBusy.add(id)
    busyIds.value = nextBusy
    error.value = null
    try {
      await applyLearningSuggestion(id, scope)
      suggestions.value = suggestions.value.filter((item) => item.id !== id)
      if (activeProjectId.value !== undefined) {
        memories.value = await listProjectMemories(activeProjectId.value)
      }
      return true
    } catch (err) {
      error.value = t('memory.suggestions.applyError', { error: String(err) })
      return false
    } finally {
      const doneBusy = new Set(busyIds.value)
      doneBusy.delete(id)
      busyIds.value = doneBusy
    }
  }

  async function dismiss(id: string): Promise<boolean> {
    const nextBusy = new Set(busyIds.value)
    nextBusy.add(id)
    busyIds.value = nextBusy
    error.value = null
    try {
      await dismissLearningSuggestion(id)
      suggestions.value = suggestions.value.filter((item) => item.id !== id)
      return true
    } catch (err) {
      error.value = t('memory.suggestions.dismissError', { error: String(err) })
      return false
    } finally {
      const doneBusy = new Set(busyIds.value)
      doneBusy.delete(id)
      busyIds.value = doneBusy
    }
  }

  async function resolveAll(ids: readonly string[], action: (id: string) => Promise<boolean>): Promise<void> {
    for (const id of ids) await action(id)
  }

  const applyAll = (ids: readonly string[]): Promise<void> => resolveAll(ids, (id) => apply(id))
  const dismissAll = (ids: readonly string[]): Promise<void> => resolveAll(ids, dismiss)

  async function addMemory(fact: string, category?: MemoryCategory): Promise<boolean> {
    const projectId = activeProjectId.value
    if (projectId === undefined) return false
    adding.value = true
    error.value = null
    try {
      await saveProjectMemory(projectId, fact, category)
      memories.value = await listProjectMemories(projectId)
      return true
    } catch (err) {
      error.value = t('memory.suggestions.addError', { error: String(err) })
      return false
    } finally {
      adding.value = false
    }
  }

  async function forgetMemory(memoryId: string): Promise<boolean> {
    const projectId = activeProjectId.value
    if (projectId === undefined) return false
    const nextBusy = new Set(busyIds.value)
    nextBusy.add(memoryId)
    busyIds.value = nextBusy
    error.value = null
    try {
      const deleted = await forgetProjectMemory(projectId, memoryId)
      if (deleted) {
        memories.value = memories.value.filter((item) => item.id !== memoryId)
      }
      return deleted
    } catch (err) {
      error.value = t('memory.suggestions.forgetError', { error: String(err) })
      return false
    } finally {
      const doneBusy = new Set(busyIds.value)
      doneBusy.delete(memoryId)
      busyIds.value = doneBusy
    }
  }

  async function triggerReview(projectId: number): Promise<ReviewOutcome | null> {
    reviewing.value = true
    error.value = null
    try {
      const outcome = await runMemoryReview(projectId)
      await load(projectId)
      return outcome
    } catch (err) {
      error.value = t('memory.suggestions.reviewError', { error: String(err) })
      return null
    } finally {
      reviewing.value = false
    }
  }

  async function bindEvents(): Promise<void> {
    if (unlisten !== null || disposed) return
    if (bindingPromise !== null) return bindingPromise
    bindingPromise = (async () => {
      const fn = await listen<VokiaEvent>(VOKIA_EVENT, (event) => {
        const payload = event.payload
        if (payload.type !== 'learning-suggestions-changed') return
        if (activeProjectId.value !== undefined && payload.projectId !== activeProjectId.value) return
        void load(activeProjectId.value ?? payload.projectId)
        if (payload.newCount > 0) {
          const moments = useMoments()
          const navigation = useNavigation()
          moments.emitMoment({
            kind: 'memory',
            dedupeKey: `learning:${payload.projectId}:${payload.newCount}`,
            title:
              payload.newCount === 1
                ? t('memory.suggestions.momentSingleTitle')
                : t('memory.suggestions.momentMultiTitle', { count: payload.newCount }),
            text: t('memory.suggestions.momentText'),
            actionLabel: t('memory.suggestions.momentAction'),
            confirmText: t('memory.suggestions.momentConfirm'),
            onAccept: () => {
              navigation.goTo('memoria')
            },
          })
        }
      })
      if (disposed) {
        fn()
      } else {
        unlisten = fn
      }
    })().finally(() => {
      bindingPromise = null
    })
    return bindingPromise
  }

  watch(
    () => projects.selected?.id,
    (nextId, prevId) => {
      if (nextId === prevId) return
      if (activeProjectId.value !== undefined || unlisten !== null) {
        void load(nextId)
      }
    },
  )

  return {
    suggestions,
    memories,
    loading,
    reviewing,
    error,
    busyIds,
    snoozedIds,
    snooze,
    agentFilter,
    searchQuery,
    categoryFilter,
    adding,
    visibleMemories,
    pendingMemorySuggestions,
    pendingCleanupSuggestions,
    applyAll,
    dismissAll,
    setAgentFilter,
    clearFilters,
    pendingSuggestions,
    pendingCount,
    pendingMemoryCount,
    pendingSkillCount,
    load,
    apply,
    dismiss,
    forgetMemory,
    addMemory,
    triggerReview,
    bindEvents,
  }
})

export function registerLearningSuggestionEvents(): void {
  // Quem trata é bindEvents, só enquanto a página de memória está aberta; registrado para não virar aviso de evento sem handler.
  onEvent('learning-suggestions-changed', () => {})
}
