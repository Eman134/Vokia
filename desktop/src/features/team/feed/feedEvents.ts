import { t } from '../../../i18n'
import { GENERAL_CHANNEL_ID } from '../../channels/channelRouting'
import { replicaOf } from '../agentCopies'
import { agentName } from '../agents'
import { onEvent } from '../eventRegistry'
import type { Agent, VokiaGoalState, VokiaRequestSettled } from '../events'
import { goalNotice } from '../goalCopy'
import type { FeedEntry } from '../timeline'
import type { AgentStateMaps } from './useAgentStateMaps'
import type { LiveActivity } from './useLiveActivity'
import type { PermissionRequests } from './usePermissionRequests'

// Resolve quem está em turno ativo na MESMA conversa da mensagem (evita acionar o agente base quando
// quem recebeu foi uma réplica ou quando o agente base trabalha em outra conversa).
function activeSpeakerInConversation(
  maps: AgentStateMaps,
  to: Agent,
  itemId: string | undefined,
  channelId: number | undefined,
): Agent | null {
  const candidates = Object.entries(maps.states.value)
    .filter(([agent, state]) => state === 'thinking' && (agent === to || replicaOf(agent)?.base === to))
    .map(([agent]) => agent)
  const expectedChannel = channelId ?? GENERAL_CHANNEL_ID
  for (const agent of candidates) {
    const agentItem = maps.stateItem.value[agent]
    if (itemId !== undefined) {
      if (agentItem === itemId) return agent
    } else if (agentItem === undefined) {
      const agentChannel = maps.stateChannel.value[agent] ?? GENERAL_CHANNEL_ID
      if (agentChannel === expectedChannel) return agent
    }
  }
  return null
}

export interface FeedEventTargets {
  push: (entry: FeedEntry) => void
  notify: (text: string) => void
  isSelectedProject: (projectId: number | null | undefined) => boolean
  isOpenProject: (projectId: number | null | undefined) => boolean
  maps: AgentStateMaps
  live: LiveActivity
  permissions: PermissionRequests
  requestSettled: (event: VokiaRequestSettled) => void
}

// Alguns eventos valem para "nenhum projeto" (globais) e entram em qualquer conversa; outros só no projeto aberto.
function conversationEvents({ push, notify, isSelectedProject, isOpenProject, maps, live }: FeedEventTargets) {
  return [
    onEvent('message', (event) => {
      if (isSelectedProject(event.projectId)) {
        if (event.from === 'user') {
          const activeSpeaker = activeSpeakerInConversation(maps, event.to, event.itemId, event.channelId)
          if (activeSpeaker !== null) {
            maps.restartSince(event.projectId ?? null, activeSpeaker)
            live.noteUserMessageDuringTurn(event.projectId ?? null, activeSpeaker)
          }
        }
        push(event)
      }
    }),
    onEvent('error', push),
    onEvent('turn-continuation', (event) => isOpenProject(event.projectId) && push(event)),
    onEvent('task-result', (event) => isOpenProject(event.projectId) && push(event)),
    onEvent('usage-limit-failed', (event) => isOpenProject(event.projectId) && push({ ...event, time: Date.now() })),
    onEvent('context-compacted', (event) => {
      if (!isOpenProject(event.projectId)) return
      notify(t(`contextCompaction.${event.scope}`, { agent: agentName(event.agent), before: event.beforeTokens, after: event.afterTokens }))
    }),
    // O aviso não leva projectId no feed: só entra quando o projeto do evento é o aberto.
    onEvent('goal-state', (event: VokiaGoalState) => {
      const text = isOpenProject(event.projectId) ? goalNotice(event) : null
      if (text !== null) notify(text)
    }),
  ]
}

function agentEvents({ maps, live }: FeedEventTargets) {
  return [
    onEvent('agent-activity', live.recordTurn),
    onEvent('agent-children', live.recordChildren),
    onEvent('agent-state', (event) => {
      maps.record(event)
      live.recordState(event)
    }),
  ]
}

function permissionEvents({ permissions, requestSettled }: FeedEventTargets) {
  return [
    onEvent('permission', permissions.open),
    onEvent('permission-closed', (event) => {
      permissions.close(event.id)
    }),
    onEvent('request-settled', requestSettled),
  ]
}

// Liga os eventos do backend às partes do feed; devolve as funções que desligam cada um.
export function registerFeedEvents(targets: FeedEventTargets): (() => void)[] {
  return [...conversationEvents(targets), ...agentEvents(targets), ...permissionEvents(targets)]
}
