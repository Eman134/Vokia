import { invoke } from '@tauri-apps/api/core'
import type { Agent, AgentState, DecisionKind, DecisionQuestion, VokiaDecision } from '../events'
import type { BacklogColumn, BacklogItem } from '../../backlog/backlogTypes'

const GET_TASK_CARD_COMMAND = 'get_task_card'
const LIST_TASK_CARDS_COMMAND = 'list_task_cards'
const PAUSE_TASK_RUN_COMMAND = 'pause_task_run'
const RESUME_TASK_RUN_COMMAND = 'resume_task_run'
const SET_STAGE_REVIEW_GATE_COMMAND = 'set_stage_review_gate'
const LIST_PENDING_DECISIONS_COMMAND = 'list_pending_decisions'
const LIST_ANSWERED_DECISIONS_COMMAND = 'list_answered_decisions'

export type TaskPhase =
  | 'fila'
  | 'executando'
  | 'pausando'
  | 'pausada'
  | 'aguardando_voce'
  | 'revisao'
  | 'concluida'
  | 'parada'
  | 'falhou'

export const ENDED_PHASES: ReadonlySet<TaskPhase> = new Set(['concluida', 'parada', 'falhou'])
export const NEEDS_USER_PHASES: ReadonlySet<TaskPhase> = new Set(['aguardando_voce', 'pausada'])

export interface TaskExecution {
  id: number
  projectId: number
  itemId: string
  startedAt: number
  endedAt: number | null
  outcome: 'concluida' | 'parada' | 'falhou' | null
  pauseRequested: boolean
  error: string | null
}

export interface TaskCardStage {
  id: string
  title: string
  who: Agent
  column: BacklogColumn | null
  state: string | null
  reviewGate: boolean
}

export interface TaskCardCriterion {
  id: string
  text: string
  done: boolean
  blocked: boolean
  blockedReason?: string
}

export interface TaskCardAgent {
  agent: Agent
  itemId: string
  state: AgentState
}

export interface StoredDecision {
  id: number
  projectId: number
  itemId: string | null
  agent: Agent
  kind: DecisionKind
  title: string
  detail: string
  options: string[]
  request: string
  channelId: number | null
  createdAt: number
  resolvedAt: number | null
  answer: string | null
}

export interface LinkedArtifact {
  id: string
  kind: string
  title: string
  summary: string
  filePath?: string
  author?: Agent
  itemId: string
  executionId?: number
  createdAt: number
  updatedAt: number
}

export interface TaskCardMilestone {
  itemId: string
  text: string
  at: number
}

export type TaskCardMoment = 'andamento' | 'pergunta' | 'pausada' | 'revisao' | 'concluida' | 'parada' | 'falhou'

export interface TaskCardFace {
  phase: TaskPhase
  title: string
  criteriaDone: number
  criteriaTotal: number
  criteria: TaskCardCriterion[]
  stages: TaskCardStage[]
}

export interface TaskCardUpdate {
  id: number
  sentAt: number
  agent: Agent
  moment: TaskCardMoment
  face: TaskCardFace
}

export interface TaskCardSnapshot extends TaskCardFace {
  execution: TaskExecution
  column: BacklogColumn | null
  active: TaskCardAgent[]
  decisions: StoredDecision[]
  artifacts: LinkedArtifact[]
  milestones: TaskCardMilestone[]
  updates: TaskCardUpdate[]
}

export function getTaskCard(projectId: number, itemId: string): Promise<TaskCardSnapshot | null> {
  return invoke<TaskCardSnapshot | null>(GET_TASK_CARD_COMMAND, { projectId, itemId })
}

export function listTaskCards(projectId: number, itemId: string): Promise<TaskCardSnapshot[]> {
  return invoke<TaskCardSnapshot[]>(LIST_TASK_CARDS_COMMAND, { projectId, itemId })
}

export function pauseTaskRun(projectId: number, itemId: string): Promise<TaskExecution> {
  return invoke<TaskExecution>(PAUSE_TASK_RUN_COMMAND, { projectId, itemId })
}

export function resumeTaskRun(projectId: number, itemId: string): Promise<TaskExecution> {
  return invoke<TaskExecution>(RESUME_TASK_RUN_COMMAND, { projectId, itemId })
}

export function setStageReviewGate(projectId: number, stageId: string, enabled: boolean): Promise<BacklogItem> {
  return invoke<BacklogItem>(SET_STAGE_REVIEW_GATE_COMMAND, { projectId, stageId, enabled })
}

export interface AnsweredDecision {
  id: number
  agent: Agent
  kind: DecisionKind
  title: string
  detail: string
  options: string[]
  questions: DecisionQuestion[]
  projectId: number
  itemId: string | null
  channelId: number | null
  createdAt: number
  answer: string
}

export function listAnsweredDecisions(projectId?: number): Promise<AnsweredDecision[]> {
  return invoke<AnsweredDecision[]>(LIST_ANSWERED_DECISIONS_COMMAND, { projectId: projectId ?? null })
}

export function listPendingDecisions(projectId?: number): Promise<VokiaDecision[]> {
  return invoke<VokiaDecision[]>(LIST_PENDING_DECISIONS_COMMAND, { projectId: projectId ?? null })
}
