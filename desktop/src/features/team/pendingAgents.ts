import { i18n } from '../../i18n'
import type { Channel } from '../channels/channelsApi'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { STATE_LABELS } from './agentStateStyle'
import type { Agent, AgentState } from './events'
import type { AgentProfile } from './teamApi'
import type { ConversationScreen } from './timeline'

export type PendingState = 'thinking' | 'sending'

export interface PendingAgentEntry {
  agent: AgentProfile
  state: PendingState
  since?: number
}

export interface PendingAgentGroup {
  state: PendingState
  entries: PendingAgentEntry[]
}

export interface PendingScreenContext {
  channels: readonly Channel[]
  thread?: {
    assignee: Agent | null
    participants: readonly Agent[]
  }
  agentItems?: Readonly<Record<Agent, string | undefined>>
  agentChannels?: Readonly<Record<Agent, number | undefined>>
  triagingIds?: ReadonlySet<string>
}

const PENDING_STATE_ORDER: readonly PendingState[] = ['thinking', 'sending']

export function isPendingState(state: AgentState): state is PendingState {
  return state === 'thinking' || state === 'sending'
}

// Pedido feito num canal só aparece nele; sem canal de origem (ou fora de canal) aparece em qualquer tela.
export function isOriginInScreen(channelId: number | undefined, screen: ConversationScreen): boolean {
  if (screen.kind !== 'channel' || channelId === undefined) {
    return true
  }
  return channelId === (screen.channel === GENERAL_CHANNEL_NAME ? GENERAL_CHANNEL_ID : screen.channel)
}

export function selectPendingAgents(
  agents: readonly AgentProfile[],
  states: Record<Agent, AgentState>,
): AgentProfile[] {
  return agents.filter((agent) => isPendingState(states[agent.id] ?? 'idle'))
}

export function isAgentInScreen(
  agentId: Agent,
  screen: ConversationScreen,
  context: PendingScreenContext,
): boolean {
  switch (screen.kind) {
    case 'all':
      return true
    case 'agent':
      return (
        screen.agent === agentId &&
        context.agentItems?.[agentId] === undefined &&
        context.agentChannels?.[agentId] === undefined
      )
    case 'copy':
      return (
        screen.copyId === agentId &&
        context.agentItems?.[agentId] === undefined &&
        context.agentChannels?.[agentId] === undefined
      )
    case 'channel': {
      if (context.agentItems?.[agentId] !== undefined) {
        return false
      }
      const origin = context.agentChannels?.[agentId]
      if (origin !== undefined) {
        return origin === (screen.channel === GENERAL_CHANNEL_NAME ? GENERAL_CHANNEL_ID : screen.channel)
      }
      if (screen.channel === GENERAL_CHANNEL_NAME) {
        return true
      }
      const channel = context.channels.find((item) => item.id === screen.channel)
      return channel?.members.includes(agentId) ?? false
    }
    case 'thread': {
      const targetItem = screen.subItemId ?? screen.itemId
      if (screen.agent) {
        if (screen.agent !== agentId) return false
        return context.agentItems === undefined || context.agentItems[agentId] === targetItem
      }
      if (context.agentItems !== undefined) {
        return context.agentItems[agentId] === targetItem
      }
      if (!context.thread) {
        return false
      }
      return context.thread.assignee === agentId || context.thread.participants.includes(agentId)
    }
    case 'triage': {
      const itemId = context.agentItems?.[agentId]
      return itemId !== undefined && (context.triagingIds?.has(itemId) ?? false)
    }
    case 'logs':
      return false
  }
}

export function filterPendingAgentsForScreen(
  agents: readonly AgentProfile[],
  screen: ConversationScreen,
  context: PendingScreenContext,
): AgentProfile[] {
  return agents.filter((agent) => isAgentInScreen(agent.id, screen, context))
}

export function groupPendingAgentsByState(
  agents: readonly AgentProfile[],
  states: Record<Agent, AgentState>,
  stateSince: Partial<Record<Agent, number>> = {},
): PendingAgentGroup[] {
  const buckets: Record<PendingState, PendingAgentEntry[]> = {
    thinking: [],
    sending: [],
  }

  for (const agent of agents) {
    const state = states[agent.id] ?? 'idle'
    if (!isPendingState(state)) {
      continue
    }
    buckets[state].push({
      agent,
      state,
      since: stateSince[agent.id],
    })
  }

  return PENDING_STATE_ORDER.filter((state) => buckets[state].length > 0).map((state) => ({
    state,
    entries: buckets[state],
  }))
}

export function formatPendingStatusLabel(groups: readonly PendingAgentGroup[]): string | undefined {
  if (groups.length === 0) {
    return undefined
  }
  return groups
    .map((group) => {
      const names = group.entries.map((entry) => entry.agent.name).join(', ')
      return i18n.global.t(
        'team.pendingStatus',
        { names, state: STATE_LABELS[group.state] },
        group.entries.length,
      )
    })
    .join('; ')
}
