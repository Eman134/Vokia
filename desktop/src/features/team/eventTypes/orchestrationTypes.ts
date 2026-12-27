import type { OrchTaskStage } from '../../orchestration/orchestrationTypes'
import type { RouteReason, StepClass } from '../../routing/routingApi'
import type { TaskCardSnapshot } from '../taskCard/taskCardApi'
import type { ModelTier } from '../teamApi'
import type { Agent } from './messageTypes'

export interface VokiaContextCompacted {
  type: 'context-compacted'
  projectId: number
  agent: Agent
  itemId: string | null
  scope: 'session'
  beforeTokens: number
  afterTokens: number
}

export interface VokiaStepRouted {
  type: 'step-routed'
  projectId: number
  agent: string
  itemId: string | null
  class: StepClass
  tier: ModelTier | null
  model: string
  effort: string | null
  reasons: RouteReason[]
  userChosen: boolean
}

export interface VokiaEconomyLevelChanged {
  type: 'economy-level-changed'
  level: 'normal' | 'economic'
  auto: boolean
}

export type DecisionKind =
  | 'aprovacao'
  | 'escolha'
  | 'pergunta'
  | 'revisao'
  | 'validacao'
  | 'consentimento'
  | 'acao_manual'
  | 'plano'
  | 'fast_path'

export interface DecisionQuestion {
  title: string
  options: string[]
  multi: boolean
  recommended?: string
}

export interface VokiaDecision {
  type: 'decision'
  id: number
  agent: Agent
  kind: DecisionKind
  title: string
  detail: string
  options: string[]
  questions?: DecisionQuestion[]
  projectId: number | null
  itemId: string | null
  channelId?: number
  roomId?: string | null
  continuesThread?: boolean
}

export interface VokiaDecisionResolved {
  type: 'decision-resolved'
  id: number
  answer?: string
}

export interface VokiaRequestSettled {
  type: 'request-settled'
  runId: number
  projectId: number
  outcome: 'finished' | 'failed' | 'paused'
}

export type ConsoleKind = 'start' | 'text' | 'tool' | 'output' | 'error' | 'permission' | 'done' | 'failed'

export interface ConsoleEntry {
  seq: number
  kind: ConsoleKind
  text: string
  time: number
}

export interface VokiaConsoleLine extends ConsoleEntry {
  type: 'console-line'
  agent: Agent
  projectId: number
}

export interface VokiaTaskResult {
  type: 'task-result'
  projectId: number
  objective: string
  concluded: boolean
  turns: number
  agents: Agent[]
  time: number
  channelId?: number | null
  itemId?: string | null
}

export type GoalState = 'atingido' | 'incompleto' | 'sem-avanco' | 'repetindo'

export interface VokiaGoalState {
  type: 'goal-state'
  projectId: number
  state: GoalState | null
  objective: string
  reason: string
  checks: number
}

export interface VokiaBatchProgress {
  type: 'batch-progress'
  projectId: number
  leader: Agent
  itemId?: string
  returned: number
  total: number
  running: Agent[]
  dispatched?: Agent[]
  returnedAgents?: Agent[]
  done: boolean
}

export interface VokiaTaskCardUpdated {
  type: 'task-card-updated'
  projectId: number
  itemId: string
  card: TaskCardSnapshot
}

export interface VokiaTaskStage {
  type: 'task-stage'
  stage: OrchTaskStage
}
