import { computed } from 'vue'
import { defineStore } from 'pinia'
import { GENERAL_CHANNEL_ID } from '../channels/channelRouting'
import type { Agent } from '../team/events'
import { useFeed } from '../team/useFeed'
import { belongsToThread } from './decisionThread'
import { useDecisions } from './useDecisions'

export interface WaitingRequest {
  key: string
  agent: Agent
  title: string
  projectId: number | null
  itemId: string | null
  channelId: number | null
  roomId?: string | null
}

// Tudo que espera o usuário em qualquer projeto. Só indica: quem responde é a conversa de origem.
export const useAttention = defineStore('attention', () => {
  const feed = useFeed()
  const decisions = useDecisions()

  const waiting = computed<WaitingRequest[]>(() => [
    ...feed.permissions.map((permission) => ({
      key: `permissao-${permission.id}`,
      agent: permission.agent,
      title: permission.detail || permission.tool,
      projectId: permission.projectId,
      itemId: permission.itemId ?? null,
      channelId: permission.channelId ?? null,
      roomId: permission.roomId ?? null,
    })),
    ...decisions.pending.map((decision) => ({
      key: `decisao-${decision.id}`,
      agent: decision.agent,
      title: decision.title,
      projectId: decision.projectId,
      itemId: decision.itemId ?? null,
      channelId: decision.channelId ?? null,
      roomId: decision.roomId ?? null,
    })),
  ])

  function threadWaits(projectId: number, itemId: string): boolean {
    return waiting.value.some((request) => request.projectId === projectId && request.itemId !== null && belongsToThread(request.itemId, itemId))
  }

  function channelWaits(projectId: number, channelId: number): boolean {
    return waiting.value.some(
      (request) =>
        !request.roomId &&
        request.projectId === projectId &&
        request.itemId === null &&
        (request.channelId ?? GENERAL_CHANNEL_ID) === channelId,
    )
  }

  function roomWaits(roomId: string): boolean {
    return waiting.value.some((request) => request.roomId === roomId)
  }

  function countOf(projectId: number): number {
    return waiting.value.filter((request) => request.projectId === projectId).length
  }

  return { waiting, threadWaits, channelWaits, roomWaits, countOf }
})
