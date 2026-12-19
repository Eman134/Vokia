import type { Agent, AgentState, TurnActivity, TurnPlan } from './messageTypes'

export interface AgentChildNode {
  id: string
  kind: 'session' | 'process'
  label: string
  state: AgentState
  pid?: number
  parentPid?: number
}

export interface VokiaAgentState {
  type: 'agent-state'
  agent: Agent
  state: AgentState
  projectId: number | null
  channelId?: number
  itemId?: string
}

export interface VokiaAgentChildren {
  type: 'agent-children'
  agent: Agent
  projectId: number | null
  itemId?: string
  children: AgentChildNode[]
}

export interface AgentPause {
  projectId: number
  agent: Agent
}

export interface VokiaAgentPausesChanged {
  type: 'agent-pauses-changed'
  pauses: AgentPause[]
}

export interface VokiaAgentNamed {
  type: 'agent-named'
  projectId: number
  agent: Agent
  name: string
}

export interface VokiaAgentActivity {
  type: 'agent-activity'
  agent: Agent
  projectId: number
  activity: TurnActivity
  itemId?: string
}

export interface VokiaTurnPlanUpdated {
  type: 'turn-plan-updated'
  projectId: number
  agent: Agent
  cardId?: string
  turnId: string
  plan: TurnPlan
}

export type ContinuationTrigger = 'plan' | 'next_step' | 'finish_check' | 'plan_save' | 'compaction' | 'provider_exit'

export interface VokiaTurnContinuation {
  type: 'turn-continuation'
  projectId: number
  agent: Agent
  trigger: ContinuationTrigger
  attempt: number
  maxAttempts: number
  marker: string
  time: number
  channelId?: number
  itemId?: string
}
