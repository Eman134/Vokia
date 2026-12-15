import { computed, ref, watch, type Ref } from 'vue'
import { useNavigation } from '../../../shell/useNavigation'
import { applySelectionClick, createEmptySelection, reconcileSelection } from '../batchSelection'
import type { BacklogItem, BacklogState } from '../backlogTypes'
import { effectivePlanState } from '../cardAction'
import { useItemPlan } from '../useItemPlan'
import { useTriage } from '../useTriage'

const NON_TRIAGEABLE_STATES: readonly BacklogState[] = ['gerando', 'triagem', 'proposto']

// Seleção em lote dos cards do Backlog para triagem; shift seleciona o intervalo na ordem exibida.
export function useTriageSelection(backlogCards: Ref<readonly BacklogItem[]>) {
  const itemPlan = useItemPlan()
  const triage = useTriage()
  const navigation = useNavigation()
  const selection = ref(createEmptySelection())

  function canSelect(item: BacklogItem): boolean {
    return !NON_TRIAGEABLE_STATES.includes(effectivePlanState(itemPlan.stateFor(item), item)) && !triage.isQueued(item.id)
  }

  const selectableIds = computed(() => backlogCards.value.filter(canSelect).map((item) => item.id))

  function clear(): void {
    selection.value = createEmptySelection()
  }

  function toggle(itemId: string, shiftKey: boolean): void {
    selection.value = applySelectionClick({
      selected: selection.value.selected,
      anchorId: selection.value.anchorId,
      orderedIds: selectableIds.value,
      targetId: itemId,
      shiftKey,
    })
  }

  function triageSelected(): void {
    const ordered = selectableIds.value.filter((id) => selection.value.selected.has(id))
    if (ordered.length === 0) return
    triage.enqueueBatch(ordered)
    clear()
    navigation.openTriage(ordered.at(-1)!)
  }

  watch(selectableIds, (ids) => {
    selection.value = reconcileSelection(selection.value, ids)
  })

  return { selection, canSelect, isSelected: (id: string) => selection.value.selected.has(id), clear, toggle, triageSelected }
}

export type TriageSelection = ReturnType<typeof useTriageSelection>
