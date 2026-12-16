import { ref } from 'vue'
import { useFeed } from '../../team/useFeed'
import type { ItemPlanEntry } from '../backlogApi'
import type { BacklogItem, Sprint } from '../backlogTypes'

export function createBacklogState() {
  const feed = useFeed()
  const items = ref<BacklogItem[]>([])
  const planEntries = ref<ItemPlanEntry[]>([])
  const sprints = ref<Sprint[]>([])
  const openId = ref<string | null>(null)
  const loadedProjectId = ref<number | null>(null)

  function find(id: string): BacklogItem | undefined {
    return items.value.find((item) => item.id === id)
  }

  // Item com erro de leitura é mostrado, mas não abre nem muda: o banco guarda dado que o app não consegue ler.
  function editable(id: string): BacklogItem | undefined {
    const item = find(id)
    return item?.error ? undefined : item
  }

  function reportError(error: unknown): void {
    feed.feed.push({ type: 'error', message: error instanceof Error ? error.message : String(error) })
  }

  function clearLoaded(): void {
    items.value = []
    planEntries.value = []
    sprints.value = []
    loadedProjectId.value = null
    openId.value = null
  }

  return { items, planEntries, sprints, openId, loadedProjectId, editable, reportError, clearLoaded }
}

export type BacklogState = ReturnType<typeof createBacklogState>
