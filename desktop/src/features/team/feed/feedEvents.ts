import { GENERAL_CHANNEL_ID } from '../../channels/channelRouting'
import { t } from '../../../i18n'
import { agentName } from '../agents'
import { onEvent } from '../eventRegistry'
import type { VokiaGoalState, VokiaRequestSettled } from '../events'
import { goalNotice } from '../goalCopy'
import type { FeedEntry } from '../timeline'
import type { AgentStateMaps } from './useAgentStateMaps'
import type { LiveActivity } from './useLiveActivity'
import type { PermissionRequests } from './usePermissionRequests'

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
function conversationEvents({ push, notify, isSelectedProject, isOpenProject }: FeedEventTargets) {
  return [
    onEvent('message', (event) => isSelectedProject(event.projectId) && push(event)),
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

function permissionEvents({ push, isSelectedProject, permissions, requestSettled }: FeedEventTargets) {
  return [
    onEvent('permission', permissions.open),
    onEvent('permission-closed', (event) => {
      const closed = permissions.close(event.id)
      if (closed && isSelectedProject(event.projectId)) {
        push({
          type: 'permission-result',
          agent: closed.agent,
          detail: closed.detail,
          outcome: event.outcome,
          time: Date.now(),
          channelId: closed.channelId ?? (closed.itemId ? undefined : GENERAL_CHANNEL_ID),
          itemId: closed.itemId,
        })
      }
    }),
    onEvent('permission-by-rule', (event) => {
      if (event.mode === 'bypass') return
      if (isSelectedProject(event.projectId)) {
        push({
          type: 'permission-result',
          agent: event.agent,
          detail: event.detail,
          outcome: event.mode ?? 'project-rule',
          time: Date.now(),
          channelId: event.channelId,
          itemId: event.itemId,
        })
      }
    }),
    onEvent('request-settled', requestSettled),
  ]
}

// Liga os eventos do backend às partes do feed; devolve as funções que desligam cada um.
export function registerFeedEvents(targets: FeedEventTargets): (() => void)[] {
  return [...conversationEvents(targets), ...agentEvents(targets), ...permissionEvents(targets)]
}
