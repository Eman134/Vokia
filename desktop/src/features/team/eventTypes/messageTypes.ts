import type { WorkspaceDiffLine } from '../../workspaceTree/workspaceTreeApi'

export type Agent = string

export type Speaker = 'user' | Agent

export type AgentState = 'sending' | 'thinking' | 'waiting' | 'idle'

export type ToolCategory = 'read' | 'edit' | 'command' | 'search' | 'list' | 'web' | 'mcp' | 'app' | 'agent' | 'plan' | 'other'

export type ToolStatus = 'running' | 'ok' | 'failed'

export type CommandDomain =
  | 'team'
  | 'projects'
  | 'channels'
  | 'backlog'
  | 'artifacts'
  | 'attachments'
  | 'agents'
  | 'roles'
  | 'orchestration'
  | 'providers'
  | 'settings'
  | 'usage'
  | 'analytics'
  | 'search'
  | 'learning'

export type ToolDetail =
  | { kind: 'read'; from: number; to: number }
  | { kind: 'found'; count: number; names: string[] }
  | { kind: 'created'; id?: string }
  | { kind: 'updated'; taskId: string; status: string }
  | { kind: 'started'; cardId: string }
  | { kind: 'command'; command: string; domain?: CommandDomain; subject?: string }

export interface ToolChange {
  added: string
  removed?: string
  lines?: WorkspaceDiffLine[]
  hiddenLines?: number
}

export interface ToolActivity {
  callId: string
  name: string
  category: ToolCategory
  target: string
  status: ToolStatus
  description?: string
  added?: number
  removed?: number
  change?: ToolChange
  durationMs?: number
  detail?: ToolDetail
  result?: string
  exitCode?: number
  args?: string
}

export type TurnPlanStepStatus = 'pending' | 'in_progress' | 'completed'

export interface TurnPlanStep {
  id: string
  text: string
  activeText?: string
  status: TurnPlanStepStatus
}

export interface TurnPlan {
  explanation?: string
  steps: TurnPlanStep[]
}

export interface TurnPlanSnapshot {
  projectId: number
  agent: Agent
  cardId?: string
  turnId: string
  plan: TurnPlan
  updatedAt: number
  active: boolean
}

export interface TurnActivity {
  thinkingMs?: number
  thinkingText?: string
  tools: ToolActivity[]
  currentStepLabel?: string
  plan?: TurnPlan
  // Resposta curta a uma mensagem que o usuário mandou durante o turno.
  userReply?: string
  // Texto acumulado em tempo real enquanto o turno ainda está em andamento.
  partialText?: string
}

export interface RequestProposal {
  title: string
  detail: string
}

export interface TurnUsage {
  provider?: string
  model?: string
  inputTokens?: number
  outputTokens?: number
  cachedInputTokens?: number
  cacheWriteTokens?: number
  thoughtTokens?: number
  costUsd?: number
  isFallback?: boolean
  contextTokens?: number
  contextWindow?: number
  durationMs?: number
  apiCalls?: number
  toolOutputBytes?: number
  compactedFrom?: number
  overLimit?: number
  economyMode?: boolean
}

export interface VokiaMessage {
  id?: number
  type: 'message'
  from: Speaker
  to: Speaker
  text: string
  time: number
  projectId: number | null
  channelId?: number
  itemId?: string
  activity?: TurnActivity
  requestProposal?: RequestProposal
  usage?: TurnUsage
  isError?: boolean
  /** true quando algum lado veio de uma instância excluída; `from`/`to` trazem o id bruto, que pode não estar em `Speaker`. */
  foreignInstance?: boolean
}

export interface FeedNotice {
  type: 'notice'
  text: string
  time: number
}

export interface VokiaError {
  type: 'error'
  message: string
}
