import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { DONE_COLUMN_NAME } from '../backlogLabels'
import { DEFAULT_COLUMN, isUnassigned } from '../backlogTypes'
import { useBacklog } from '../useBacklog'

// Cards abertos por agente, mostrados nos seletores de responsável e de delegação.
export function useAgentTaskLoad() {
  const backlog = useBacklog()
  const { t } = useI18n()

  const counts = computed<Record<string, number>>(() => {
    const result: Record<string, number> = {}
    for (const current of backlog.items) {
      if ((current.column ?? DEFAULT_COLUMN) === DONE_COLUMN_NAME || isUnassigned(current)) continue
      result[current.who] = (result[current.who] ?? 0) + 1
    }
    return result
  })

  function countLabel(count: number): string {
    return t('backlog.modal.openTasksCount', { count }, count)
  }

  return { counts, countLabel }
}
