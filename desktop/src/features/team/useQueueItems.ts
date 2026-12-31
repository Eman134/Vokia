import { computed } from 'vue'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { useProjects } from '../projects/useProjects'
import type { QueuedRequest } from './requestQueueRunner'
import type { ConversationScreen } from './timeline'
import { useFeed } from './useFeed'
import { useRequests } from './useRequests'

export function requestMatchesScreen(
  request: Pick<QueuedRequest, 'projectId' | 'itemId' | 'channelId'>,
  screen: ConversationScreen,
  selectedProjectId: number | undefined,
): boolean {
  if (selectedProjectId === undefined || request.projectId !== selectedProjectId) return false
  if (screen.kind === 'thread') {
    return request.itemId === (screen.subItemId ?? screen.itemId)
  }
  if (screen.kind === 'channel') {
    const screenChannelId = screen.channel === GENERAL_CHANNEL_NAME ? GENERAL_CHANNEL_ID : screen.channel
    return request.itemId === undefined && (request.channelId ?? GENERAL_CHANNEL_ID) === screenChannelId
  }
  if (screen.kind === 'logs' || screen.kind === 'triage') return false
  return true
}

// Pendentes da conversa aberta: na thread, os do card/sub-item ativo; no canal, apenas pedidos daquele canal sem itemId;
// na visão geral (`all`), todos os pendentes do projeto.
export function useQueueItems() {
  const feed = useFeed()
  const projects = useProjects()
  const requests = useRequests()
  return computed(() =>
    requests.projectQueue.filter((request) => requestMatchesScreen(request, feed.screen, projects.selected?.id)),
  )
}
