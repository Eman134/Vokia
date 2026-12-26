import { computed } from 'vue'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { useFeed } from './useFeed'
import { useRequests } from './useRequests'

// Pendentes da conversa aberta: na thread, os do card/sub-item ativo; no canal, apenas pedidos daquele canal sem itemId;
// na visão geral (`all`), todos os pendentes do projeto.
export function useQueueItems() {
  const feed = useFeed()
  const requests = useRequests()
  return computed(() => {
    const screen = feed.screen
    if (screen.kind === 'thread') {
      const targetId = screen.subItemId ?? screen.itemId
      return requests.projectQueue.filter((request) => request.itemId === targetId)
    }
    if (screen.kind === 'channel') {
      const screenChannelId = screen.channel === GENERAL_CHANNEL_NAME ? GENERAL_CHANNEL_ID : screen.channel
      return requests.projectQueue.filter(
        (request) => request.itemId === undefined && (request.channelId ?? GENERAL_CHANNEL_ID) === screenChannelId,
      )
    }
    if (screen.kind === 'logs') return []
    return requests.projectQueue
  })
}
