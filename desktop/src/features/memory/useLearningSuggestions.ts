import { computed, ref } from 'vue'
import { defineStore } from 'pinia'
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
  type LearningSuggestion,
  type ProjectMemory,
  type ReviewOutcome,
  type SkillScope,
} from './learningApi'

export const useLearningSuggestions = defineStore('learningSuggestions', () => {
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
  }

  const pendingSuggestions = computed(() =>
    suggestions.value.filter((item) => item.status === 'pending'),
  )
  const pendingCount = computed(() => pendingSuggestions.value.length)
  const pendingMemoryCount = computed(
    () => pendingSuggestions.value.filter((item) => item.kind === 'memory').length,
  )
  const pendingSkillCount = computed(
    () => pendingSuggestions.value.filter((item) => item.kind === 'skill').length,
  )

  async function load(projectId?: number): Promise<void> {
    activeProjectId.value = projectId
    loading.value = true
    error.value = null
    try {
      const [sugList, memList] = await Promise.all([
        listLearningSuggestions(projectId, 'pending'),
        projectId !== undefined ? listProjectMemories(projectId) : Promise.resolve([]),
      ])
      suggestions.value = sugList
      memories.value = memList
    } catch (err) {
      error.value = t('memory.suggestions.loadError', { error: String(err) })
    } finally {
      loading.value = false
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
    if (unlisten !== null) return
    unlisten = await listen<VokiaEvent>(VOKIA_EVENT, (event) => {
      const payload = event.payload
      if (payload.type !== 'learning-suggestions-changed') return
      if (activeProjectId.value !== undefined && payload.projectId !== activeProjectId.value) return
      void load(activeProjectId.value ?? payload.projectId)
      if (payload.newCount > 0) {
        const moments = useMoments()
        const navigation = useNavigation()
        moments.emitMoment({
          kind: 'memory',
          dedupeKey: `learning:${payload.projectId}:${Date.now()}`,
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
  }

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
    triggerReview,
    bindEvents,
  }
})

export function registerLearningSuggestionEvents(): void {
  // Quem trata é bindEvents, só enquanto a página de memória está aberta; registrado para não virar aviso de evento sem handler.
  onEvent('learning-suggestions-changed', () => {})
}
