import type { Channel } from '../channels/channelsApi'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import type { Agent, AgentState } from './events'
import type { AgentProfile } from './teamApi'
import type { ConversationScreen } from './timeline'

export type PendingState = 'thinking' | 'sending'
// Quem espera outros agentes segue visível na conversa, mas não conta como trabalhando (isPendingState).
export type VisibleTurnState = PendingState | 'waiting'

export interface PendingAgentEntry {
  agent: AgentProfile
  state: VisibleTurnState
  since?: number
}

export interface PendingAgentGroup {
  state: VisibleTurnState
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

const VISIBLE_STATE_ORDER: readonly VisibleTurnState[] = ['thinking', 'sending', 'waiting']

export function isPendingState(state: AgentState): state is PendingState {
  return state === 'thinking' || state === 'sending'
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
    case 'channel': {
      if (context.agentItems?.[agentId] !== undefined) {
        return false
      }
      const origin = context.agentChannels?.[agentId]
      if (origin === undefined) {
        return false
      }
      return origin === (screen.channel === GENERAL_CHANNEL_NAME ? GENERAL_CHANNEL_ID : screen.channel)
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
  const buckets: Record<VisibleTurnState, PendingAgentEntry[]> = {
    thinking: [],
    sending: [],
    waiting: [],
  }

  for (const agent of agents) {
    const state = states[agent.id] ?? 'idle'
    if (state === 'idle') {
      continue
    }
    buckets[state].push({
      agent,
      state,
      since: stateSince[agent.id],
    })
  }

  return VISIBLE_STATE_ORDER.filter((state) => buckets[state].length > 0).map((state) => ({
    state,
    entries: buckets[state],
  }))
}
