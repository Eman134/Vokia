import { computed } from 'vue'
import { stagesOf } from '../../artifacts/planProgress'
import { useFeed } from '../../team/useFeed'
import { CLOSED_BY_AUTOMATIC, DONE_COLUMN_NAME } from '../backlogLabels'
import { DEFAULT_COLUMN, PLANNABLE_COLUMNS, type BacklogColumn, type BacklogItem } from '../backlogTypes'
import { effectivePlanState } from '../cardAction'
import { breakdownOf } from '../planBreakdown'
import { useBacklog } from '../useBacklog'
import { useItemPlan } from '../useItemPlan'
import { useRunItem } from '../useRunItem'
import { useStageFlow } from '../useStageFlow'
import { useTriage } from '../useTriage'

// Estado derivado do card aberto que o cabeçalho, o corpo e o rodapé do modal compartilham.
export function useTaskItem(source: () => BacklogItem | null) {
  const backlog = useBacklog()
  const itemPlan = useItemPlan()
  const runItem = useRunItem()
  const triage = useTriage()
  const feed = useFeed()
  const stageFlow = useStageFlow()

  const item = computed(source)
  const column = computed(() => item.value?.column ?? DEFAULT_COLUMN)
  const planState = computed(() =>
    item.value ? effectivePlanState(itemPlan.stateFor(item.value), item.value) : 'vazio',
  )
  const hasPlan = computed(() => planState.value === 'proposto' || planState.value === 'vinculado')
  const showsPlanSection = computed(() => planState.value !== 'vazio' || PLANNABLE_COLUMNS.includes(column.value))
  // Só o card concluído pela validação automática pode ser reaberto por aqui; o manual o usuário mesmo moveu.
  const autoClosed = computed(
    () => column.value === DONE_COLUMN_NAME && item.value?.closedBy === CLOSED_BY_AUTOMATIC,
  )
  const isActiveRun = computed(
    () => item.value !== null && (runItem.isRunning(item.value.id) || column.value === 'In progress'),
  )
  const hasActiveAgent = computed(
    () => item.value !== null && feed.activeAgentsForItems(new Set([item.value.id])).size > 0,
  )
  const isActivelyTriaging = computed(
    () =>
      item.value !== null &&
      (triage.isRunning(item.value.id) ||
        triage.isQueued(item.value.id) ||
        (planState.value === 'triagem' && hasActiveAgent.value)),
  )
  const isPlanBusy = computed(() => planState.value === 'gerando' || isActivelyTriaging.value)
  const breakdown = computed(() => {
    const current = item.value
    if (!current) return undefined
    return breakdownOf(current, itemPlan.proposalFor(current), stagesOf(backlog.items, current.id), stageFlow.value)
  })

  // Levar a proposta para "In progress" equivale a aprová-la.
  function moveTo(target: BacklogColumn): void {
    const current = item.value
    if (!current) return
    if (target === 'In progress' && planState.value === 'proposto') itemPlan.accept(current.id)
    backlog.moveTo(current.id, target)
  }

  return { item, column, planState, hasPlan, showsPlanSection, autoClosed, isActiveRun, isActivelyTriaging, isPlanBusy, breakdown, moveTo }
}

export type TaskItemState = ReturnType<typeof useTaskItem>
