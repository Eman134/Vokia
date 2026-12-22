import { computed } from 'vue'
import { useFeed } from './useFeed'
import { useRequests } from './useRequests'

// Pendentes da conversa aberta: os do agente (ou da instância) na tela dele, os do card na thread, e os do projeto
// nas demais telas.
export function useQueueItems() {
  const feed = useFeed()
  const requests = useRequests()
  return computed(() => {
    const screen = feed.screen
    if (screen.kind === 'thread') return requests.projectQueue.filter((request) => request.itemId === screen.itemId)
    return requests.projectQueue
  })
}
