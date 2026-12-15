import { ref, type Ref } from 'vue'
import { useShortcuts } from '../../../ui/useShortcuts'
import type { BacklogItem } from '../backlogTypes'
import { useBacklog } from '../useBacklog'
import { useItemPlan } from '../useItemPlan'

interface BoardShortcutTargets {
  visibleItems: Ref<readonly BacklogItem[]>
  focusSearch: () => void
}

// Atalhos de uma tecla só valem com o quadro à vista: nenhum card nem diálogo de plano aberto.
export function useBoardShortcuts(targets: BoardShortcutTargets) {
  const backlog = useBacklog()
  const itemPlan = useItemPlan()
  const helpOpen = ref(false)
  const focusedCardId = ref<string | null>(null)

  function moveFocus(delta: -1 | 1): void {
    const ids = targets.visibleItems.value.map((item) => item.id)
    if (ids.length === 0) return
    const current = focusedCardId.value ? ids.indexOf(focusedCardId.value) : -1
    const next = current === -1 ? (delta > 0 ? 0 : ids.length - 1) : (current + delta + ids.length) % ids.length
    focusedCardId.value = ids[next]
  }

  const boardInFront = () => backlog.openId === null && itemPlan.dialogItemId === null

  useShortcuts(
    {
      n: () => backlog.startRequest(),
      '/': targets.focusSearch,
      j: () => moveFocus(1),
      k: () => moveFocus(-1),
      Enter: () => {
        if (focusedCardId.value) backlog.open(focusedCardId.value)
      },
      '?': () => {
        helpOpen.value = !helpOpen.value
      },
    },
    { enabled: boardInFront },
  )

  return { helpOpen, boardInFront }
}
