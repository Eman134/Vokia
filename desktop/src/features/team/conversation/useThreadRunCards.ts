import { computed, ref, watch, type Ref } from 'vue'
import { useProjects } from '../../projects/useProjects'
import { ENDED_PHASES } from '../taskCard/taskCardApi'
import { useTaskCards } from '../taskCard/useTaskCards'

// Cards de execução da thread aberta; o vivo (última execução ainda não encerrada) ganha o mini-card que o segue.
export function useThreadRunCards(threadRootId: Ref<string | undefined>) {
  const projects = useProjects()
  const taskCards = useTaskCards()
  const liveElement = ref<HTMLElement | null>(null)

  const cards = computed(() => (threadRootId.value ? taskCards.cardsOf(projects.selected?.id ?? null, threadRootId.value) : []))
  const byId = computed(() => new Map(cards.value.map((card) => [card.execution.id, card])))
  const latest = computed(() => cards.value.at(-1))
  const live = computed(() => (latest.value && !ENDED_PHASES.has(latest.value.phase) ? latest.value : undefined))

  watch(
    [threadRootId, () => projects.selected?.id],
    ([itemId, projectId]) => {
      if (itemId && projectId !== undefined) void taskCards.load(projectId, itemId)
    },
    { immediate: true },
  )

  function bind(executionId: number, element: unknown): void {
    if (executionId !== live.value?.execution.id) return
    liveElement.value = element instanceof HTMLElement ? element : null
  }

  return { byId, latest, live, liveElement, bind }
}

export type ThreadRunCards = ReturnType<typeof useThreadRunCards>
