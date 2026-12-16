import { computed } from 'vue'
import { isUnassigned } from '../../backlog/backlogTypes'
import { sortTriageItems } from '../../backlog/triageOrder'
import { useBacklog } from '../../backlog/useBacklog'
import { useTriage } from '../../backlog/useTriage'
import { useFeed } from '../useFeed'

// Na tela de triagem a mensagem vai para o card escolhido (o mais recente quando nenhum foi escolhido).
export function useTriageTarget() {
  const backlog = useBacklog()
  const triage = useTriage()
  const feed = useFeed()
  const items = computed(() => sortTriageItems(backlog.items.filter((item) => backlog.triagingIds.has(item.id)), feed.feed))
  const selected = computed(() => {
    if (feed.screen.kind !== 'triage') return null
    return items.value.find((item) => item.id === triage.selectedTriageId) ?? items.value.at(-1) ?? null
  })
  const target = computed(() => {
    const item = selected.value
    return item ? { itemId: item.id, agent: isUnassigned(item) ? null : item.who, label: item.publicId ?? item.id } : null
  })

  function select(itemId: string): void {
    triage.selectedTriageId = itemId
  }

  return { items, selected, target, select }
}
