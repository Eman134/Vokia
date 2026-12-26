import { computed, ref, watch, type Ref } from 'vue'
import { useProjects } from '../../projects/useProjects'
import { ENDED_PHASES, NEEDS_USER_PHASES, type TaskCardSnapshot, type TaskCardUpdate } from '../taskCard/taskCardApi'
import { hasCardContent } from '../taskCard/taskRunView'
import { useTaskCards } from '../taskCard/useTaskCards'
import { runUpdateKey } from '../timeline'

// Um envio do card na conversa. `previous` é o envio anterior da mesma execução; `next`, o que o congelou.
export interface SentRunCard {
  key: string
  card: TaskCardSnapshot
  update: TaskCardUpdate
  previous?: TaskCardUpdate
  next?: TaskCardUpdate
}

export function sentRunCards(cards: readonly TaskCardSnapshot[]): SentRunCard[] {
  const sent: SentRunCard[] = cards.flatMap((card) =>
    card.updates.map((update, index) => ({
      key: runUpdateKey(card.execution.id, index),
      card,
      update,
      previous: card.updates[index - 1],
    })),
  )
  return sent.map((entry, index) => ({ ...entry, next: sent[index + 1]?.update }))
}

// Cards enviados na thread aberta; só o último acompanha a task, e o mini-card o segue enquanto ela não encerra.
export function useThreadRunCards(threadRootId: Ref<string | undefined>) {
  const projects = useProjects()
  const taskCards = useTaskCards()
  const currentElement = ref<HTMLElement | null>(null)

  const cards = computed(() => (threadRootId.value ? taskCards.cardsOf(projects.selected?.id ?? null, threadRootId.value) : []))
  const sent = computed(() => sentRunCards(cards.value))
  const byKey = computed(() => new Map(sent.value.map((entry) => [entry.key, entry])))
  const currentKey = computed(() => sent.value.at(-1)?.key)
  const latest = computed(() => cards.value.at(-1))
  const live = computed(() => (latest.value && !ENDED_PHASES.has(latest.value.phase) ? latest.value : undefined))

  // Card vivo sem conteúdo não é desenhado: atalho e Parar não podem depender dele.
  const shownLive = computed(() => {
    const card = live.value
    return card && hasCardContent(card, Number(NEEDS_USER_PHASES.has(card.phase))) ? card : undefined
  })

  watch(
    [threadRootId, () => projects.selected?.id],
    ([itemId, projectId]) => {
      if (itemId && projectId !== undefined) void taskCards.load(projectId, itemId)
    },
    { immediate: true },
  )

  // O card novo pode nascer fora da lista virtualizada: sem isto, o atalho seguiria o card que acabou de congelar.
  watch(currentKey, () => {
    currentElement.value = null
  })

  function bind(key: string, element: unknown): void {
    if (key !== currentKey.value) return
    currentElement.value = element instanceof HTMLElement ? element : null
  }

  return { byKey, currentKey, latest, live, shownLive, currentElement, bind }
}

export type ThreadRunCards = ReturnType<typeof useThreadRunCards>
