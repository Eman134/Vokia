import { ref, watch } from 'vue'
import { useProjects } from '../../projects/useProjects'
import type { BacklogItem } from '../backlogTypes'
import { checkCardPr, openCardPr, type PrStatusReport } from '../cardDeliveryApi'
import { useBacklog } from '../useBacklog'

export function useCardPr(item: () => BacklogItem) {
  const projects = useProjects()
  const backlog = useBacklog()
  const opening = ref(false)
  const report = ref<PrStatusReport | null>(null)
  const error = ref<string | null>(null)

  async function open(): Promise<void> {
    const projectId = projects.selected?.id
    if (!projectId || opening.value) return
    opening.value = true
    error.value = null
    try {
      report.value = await openCardPr(projectId, item().id)
      await backlog.load(projectId)
    } catch (err) {
      error.value = err instanceof Error ? err.message : String(err)
    } finally {
      opening.value = false
    }
  }

  watch(
    () => [item().id, item().branch, projects.selected?.id] as const,
    async ([itemId, branch, projectId]) => {
      if (!projectId || !branch) return
      try {
        report.value = await checkCardPr(projectId, itemId)
      } catch {
        // Sem PR vinculado ainda: o botão de abrir PR continua disponível.
      }
    },
    { immediate: true },
  )

  return { opening, report, error, open }
}
