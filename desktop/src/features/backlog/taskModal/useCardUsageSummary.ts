import { ref, watch } from 'vue'
import { getCardUsageSummary, type CardUsageSummary } from '../cardUsageApi'
import { useBacklog } from '../useBacklog'

export function useCardUsageSummary(itemId: () => string) {
  const backlog = useBacklog()
  const summary = ref<CardUsageSummary | null>(null)

  async function reload(): Promise<void> {
    const id = itemId()
    const projectId = backlog.loadedProjectId
    if (projectId === null) {
      summary.value = null
      return
    }
    try {
      const fresh = await getCardUsageSummary(projectId, id)
      if (itemId() === id) summary.value = fresh
    } catch {
      summary.value = null
    }
  }

  watch([itemId, () => backlog.items], () => void reload(), { immediate: true })

  return { summary, reload }
}
