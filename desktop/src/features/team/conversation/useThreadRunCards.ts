import { computed, watch, type Ref } from 'vue'
import { useProjects } from '../../projects/useProjects'
import { ENDED_PHASES } from '../taskCard/taskCardApi'
import { useTaskCards } from '../taskCard/useTaskCards'

// Snapshot de execução da thread aberta, usado pelos passos da ActionBar e pelo subtítulo da tela.
export function useThreadRunCards(threadRootId: Ref<string | undefined>) {
  const projects = useProjects()
  const taskCards = useTaskCards()

  const cards = computed(() => (threadRootId.value ? taskCards.cardsOf(projects.selected?.id ?? null, threadRootId.value) : []))
  const latest = computed(() => cards.value.at(-1))
  const live = computed(() => (latest.value && !ENDED_PHASES.has(latest.value.phase) ? latest.value : undefined))

  watch(
    [threadRootId, () => projects.selected?.id],
    ([itemId, projectId]) => {
      if (itemId && projectId !== undefined) void taskCards.load(projectId, itemId)
    },
    { immediate: true },
  )

  return { latest, live }
}

export type ThreadRunCards = ReturnType<typeof useThreadRunCards>
