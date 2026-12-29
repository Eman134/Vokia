import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'
import {
  VOKIA_EVENT,
  type Agent,
  type OverrideReason,
  type TemporaryOverride,
  type TurnPlanSnapshot,
  type VokiaEvent,
} from './events'

export type { OverrideReason, TemporaryOverride, UnlistenFn }

const SEND_REQUEST_COMMAND = 'send_request'
const ANSWER_PERMISSION_COMMAND = 'answer_permission'
const ANSWER_DECISION_COMMAND = 'answer_decision'
const DISMISS_DECISION_COMMAND = 'dismiss_decision'
const CHECK_CONNECTION_COMMAND = 'check_connection'
const LIST_AGENT_PAUSES_COMMAND = 'list_agent_pauses'
const SET_AGENT_PAUSED_COMMAND = 'set_agent_paused'
const STOP_AGENT_TURN_COMMAND = 'stop_agent_turn'
const LIST_AGENTS_COMMAND = 'list_agents'
const AVAILABLE_PROVIDERS_COMMAND = 'available_providers'
const CREATE_AGENT_COMMAND = 'create_agent'
const UPDATE_AGENT_COMMAND = 'update_agent'
const DELETE_AGENT_COMMAND = 'delete_agent'
const SET_AGENT_INSTRUCTIONS_COMMAND = 'set_agent_instructions'
const LIST_TEMPORARY_OVERRIDES_COMMAND = 'list_temporary_overrides'
const SET_TEMPORARY_OVERRIDE_COMMAND = 'set_temporary_override'
const CLEAR_TEMPORARY_OVERRIDE_COMMAND = 'clear_temporary_override'
const CLEAR_ALL_TEMPORARY_OVERRIDES_COMMAND = 'clear_all_temporary_overrides'
const UPDATE_BUILTIN_LLM_COMMAND = 'update_builtin_llm'
const LIST_INTERRUPTED_RUNS_COMMAND = 'list_interrupted_runs'
const RESUME_INTERRUPTED_RUN_COMMAND = 'resume_interrupted_run'
const DISCARD_INTERRUPTED_RUN_COMMAND = 'discard_interrupted_run'
const LIST_QUEUED_REQUESTS_COMMAND = 'list_queued_requests'
const REQUEST_TARGET_COMMAND = 'request_target'
const ENQUEUE_QUEUED_REQUEST_COMMAND = 'enqueue_queued_request'
const UPDATE_QUEUED_REQUEST_COMMAND = 'update_queued_request'
const MOVE_QUEUED_REQUEST_COMMAND = 'move_queued_request'
const REMOVE_QUEUED_REQUEST_COMMAND = 'remove_queued_request'
const ASK_BTW_COMMAND = 'ask_btw'
const GET_TURN_PLAN_COMMAND = 'get_turn_plan'
const LIST_TURN_WORK_STEPS_COMMAND = 'list_turn_work_steps'

export interface QueuedRequestRecord {
  id: number
  projectId: number
  to: Agent
  text: string
  channelId: number | null
  itemId: string | null
  attachments: string[]
  position: number
  userAuthored: boolean
  worktreePath: string | null
}

export interface AgentPause {
  projectId: number
  agent: Agent
}

export interface InterruptedRun {
  id: number
  projectId: number
  agent: Agent
  request: string
  runId: number | null
  itemId: string | null
  startedAt: number
  leader: boolean
}

export type ModelTier = 'basic' | 'intermediate' | 'advanced'
export const DEFAULT_MODEL_TIER: ModelTier = 'intermediate'
export type ToolTransport = 'none' | 'mcp-native' | 'vokia-cli'
export type ReasoningEffort = 'low' | 'medium' | 'high' | 'xhigh' | 'max'
export type EffortMode = 'none' | 'flag' | 'model-suffix'
export type ModelGroupingMode = 'flat' | 'by-prefix-free-first'

export interface ModelEffortRule {
  pattern: string
  levels: string[]
}

export interface ReasoningEffortSpec {
  levels: string[]
  defaultLevel?: string | null
  mode?: EffortMode
  suffixSeparator?: string | null
  flagArgs?: string[]
  valueMap?: Record<string, string>
  applyToAllModels?: boolean
  modelRules?: ModelEffortRule[]
}

export interface ModelTiers {
  basic: string
  intermediate: string
  advanced: string
}

export type TierEfforts = Partial<Record<ModelTier, ReasoningEffort>>

export interface LlmTarget {
  cli: string
  modelTier?: ModelTier | null
  model?: string | null
  reasoningEffort?: ReasoningEffort | null
}

export type AgentNotificationMode = 'default' | 'needs_me' | 'mute'
export type AgentBackupMode = 'ask' | 'auto' | 'global'

export interface AgentProfile {
  id: Agent
  name: string
  role: string
  roleId?: string | null
  avatar: string
  cli: string
  model: string
  modelTier?: ModelTier | null
  reasoningEffort?: ReasoningEffort | null
  command: string
  builtin: boolean
  extraInstructions: string
  followDefaultLlm: boolean
  fallback: LlmTarget[]
  economyModel?: LlmTarget | null
  title?: string | null
  description?: string | null
  chatColor?: string | null
  extraDirs?: string[]
  notificationMode?: AgentNotificationMode | null
  backupMode?: AgentBackupMode | null
}

export interface CliPreset {
  id: string
  label: string
  enabled?: boolean
  disabledReason?: string | null
  models: string[]
  freeModels?: string[]
  defaultModel: string
  defaultCommand: string
  tiers: ModelTiers
  supportsMcp: boolean
  toolTransport?: ToolTransport
  hasNativeWebSearch?: boolean
  supportsSandbox: boolean
  modelGrouping?: ModelGroupingMode
  effort?: ReasoningEffortSpec | null
  badgeCode?: string | null
  displayOrder?: number | null
  builtinSeed: boolean
}

export interface TeamListing {
  agents: AgentProfile[]
  presets: CliPreset[]
}

export interface AgentDraft {
  name: string
  role: string
  roleId?: string | null
  avatar: string
  cli: string
  model: string
  modelTier?: ModelTier | null
  reasoningEffort?: ReasoningEffort | null
  command: string
  followDefaultLlm: boolean
  fallback: LlmTarget[]
  economyModel?: LlmTarget | null
  title?: string | null
  description?: string | null
  chatColor?: string | null
  extraDirs?: string[]
  notificationMode?: AgentNotificationMode | null
  backupMode?: AgentBackupMode | null
}

export type RequestOutcome = 'started' | 'finished' | 'failed' | 'queued' | 'paused' | 'steered'

export function sendRequest(
  text: string,
  to: Agent,
  projectId: number,
  runId?: number,
  itemId?: string,
  channelId?: number,
  attachments?: string[],
  steer?: boolean,
  userAuthored?: boolean,
  worktreePath?: string,
): Promise<RequestOutcome> {
  return invoke<RequestOutcome>(SEND_REQUEST_COMMAND, {
    text,
    to,
    projectId,
    runId,
    itemId,
    channelId,
    attachments,
    steer,
    userAuthored,
    worktreePath,
  })
}

// Instância que atenderia o pedido agora; busy quer dizer que ele entraria na fila dela.
export interface RequestTarget {
  agent: Agent
  busy: boolean
}

export function requestTarget(projectId: number, to: Agent, itemId?: string): Promise<RequestTarget> {
  return invoke<RequestTarget>(REQUEST_TARGET_COMMAND, { args: { projectId, to, itemId } })
}

export function answerPermission(
  id: string,
  allow: boolean,
  always: boolean,
  reason?: string,
  root = false,
): Promise<void> {
  return invoke<void>(ANSWER_PERMISSION_COMMAND, { id, allow, always, reason: reason ?? null, root })
}

export function answerDecision(id: number, answer: string, roomId?: string | null): Promise<void> {
  return invoke<void>(ANSWER_DECISION_COMMAND, { id, answer, roomId: roomId ?? null })
}

export function dismissDecision(id: number): Promise<void> {
  return invoke<void>(DISMISS_DECISION_COMMAND, { id })
}

export function listAgentPauses(): Promise<AgentPause[]> {
  return invoke<AgentPause[]>(LIST_AGENT_PAUSES_COMMAND)
}

export function setAgentPaused(projectId: number, agent: Agent, paused: boolean): Promise<void> {
  return invoke<void>(SET_AGENT_PAUSED_COMMAND, { projectId, agent, paused })
}

export function stopAgentTurn(
  projectId: number,
  agent: Agent,
  itemId?: string,
  channelId?: number,
): Promise<boolean> {
  return invoke<boolean>(STOP_AGENT_TURN_COMMAND, { projectId, agent, itemId, channelId })
}

export function listQueuedRequests(): Promise<QueuedRequestRecord[]> {
  return invoke<QueuedRequestRecord[]>(LIST_QUEUED_REQUESTS_COMMAND)
}

export function enqueueQueuedRequest(params: {
  projectId: number
  to: Agent
  text: string
  channelId?: number
  itemId?: string
  attachments?: string[]
  userAuthored?: boolean
  worktreePath?: string
}): Promise<QueuedRequestRecord> {
  return invoke<QueuedRequestRecord>(ENQUEUE_QUEUED_REQUEST_COMMAND, params)
}

export function updateQueuedRequest(id: number, text: string): Promise<boolean> {
  return invoke<boolean>(UPDATE_QUEUED_REQUEST_COMMAND, { id, text })
}

export function moveQueuedRequest(id: number, direction: 'up' | 'down'): Promise<boolean> {
  return invoke<boolean>(MOVE_QUEUED_REQUEST_COMMAND, { id, direction })
}

export function removeQueuedRequest(id: number): Promise<boolean> {
  return invoke<boolean>(REMOVE_QUEUED_REQUEST_COMMAND, { id })
}

export interface AskBtwResponse {
  agent: Agent
  answer: string
}

export function askBtw(params: {
  projectId?: number | null
  agent?: Agent | null
  itemId?: string | null
  question: string
}): Promise<AskBtwResponse> {
  return invoke<AskBtwResponse>(ASK_BTW_COMMAND, {
    projectId: params.projectId ?? null,
    agent: params.agent ?? null,
    itemId: params.itemId ?? null,
    question: params.question,
  })
}

export function listInterruptedRuns(): Promise<InterruptedRun[]> {
  return invoke<InterruptedRun[]>(LIST_INTERRUPTED_RUNS_COMMAND)
}

export function resumeInterruptedRun(id: number): Promise<RequestOutcome> {
  return invoke<RequestOutcome>(RESUME_INTERRUPTED_RUN_COMMAND, { id })
}

export function discardInterruptedRun(id: number): Promise<void> {
  return invoke<void>(DISCARD_INTERRUPTED_RUN_COMMAND, { id })
}

export function listAgents(): Promise<TeamListing> {
  return invoke<TeamListing>(LIST_AGENTS_COMMAND)
}

export function availableProviders(): Promise<string[]> {
  return invoke<string[]>(AVAILABLE_PROVIDERS_COMMAND)
}

export function createAgent(draft: AgentDraft): Promise<AgentProfile> {
  return invoke<AgentProfile>(CREATE_AGENT_COMMAND, { draft })
}

export function updateAgent(id: Agent, draft: AgentDraft): Promise<AgentProfile> {
  return invoke<AgentProfile>(UPDATE_AGENT_COMMAND, { id, draft })
}

export function setAgentInstructions(id: Agent, text: string): Promise<AgentProfile> {
  return invoke<AgentProfile>(SET_AGENT_INSTRUCTIONS_COMMAND, { id, text })
}

export function deleteAgent(id: Agent): Promise<void> {
  return invoke<void>(DELETE_AGENT_COMMAND, { id })
}

export function listTemporaryOverrides(): Promise<TemporaryOverride[]> {
  return invoke<TemporaryOverride[]>(LIST_TEMPORARY_OVERRIDES_COMMAND)
}

export function setTemporaryOverride(params: {
  agent: Agent
  cli: string
  modelTier?: ModelTier | null
  model?: string | null
  reasoningEffort?: ReasoningEffort | null
  reason?: OverrideReason | null
  expiresInMs?: number | null
}): Promise<TemporaryOverride> {
  return invoke<TemporaryOverride>(SET_TEMPORARY_OVERRIDE_COMMAND, {
    agent: params.agent,
    cli: params.cli,
    modelTier: params.modelTier ?? null,
    model: params.model ?? null,
    reasoningEffort: params.reasoningEffort ?? null,
    reason: params.reason ?? null,
    expiresInMs: params.expiresInMs ?? null,
  })
}

export function clearTemporaryOverride(agent: Agent): Promise<void> {
  return invoke<void>(CLEAR_TEMPORARY_OVERRIDE_COMMAND, { agent })
}

export function clearAllTemporaryOverrides(): Promise<void> {
  return invoke<void>(CLEAR_ALL_TEMPORARY_OVERRIDES_COMMAND)
}

export function updateBuiltinLlm(agent: Agent, params: {
  cli?: string | null
  modelTier?: ModelTier | null
  model?: string | null
  reasoningEffort?: ReasoningEffort | null
  fallback?: LlmTarget[] | null
  followDefaultLlm?: boolean | null
  economyModel?: LlmTarget | null
}): Promise<AgentProfile> {
  return invoke<AgentProfile>(UPDATE_BUILTIN_LLM_COMMAND, {
    agent,
    cli: params.cli ?? null,
    modelTier: params.modelTier ?? null,
    model: params.model ?? null,
    reasoningEffort: params.reasoningEffort ?? null,
    fallback: params.fallback ?? null,
    followDefaultLlm: params.followDefaultLlm ?? null,
    economyModel: params.economyModel ?? null,
  })
}

export function getTurnPlan(
  agent: Agent,
  projectId?: number,
  cardId?: string,
): Promise<TurnPlanSnapshot | null> {
  return invoke<TurnPlanSnapshot | null>(GET_TURN_PLAN_COMMAND, {
    agent,
    projectId: projectId ?? null,
    cardId: cardId ?? null,
  })
}

export interface HistoryWorkStepEntry {
  id: number
  agent: Agent
  cardId?: string
  provider?: string
  block: string
  stepCount: number
  omittedCount: number
  createdAt: number
}

export interface ListTurnWorkStepsResponse {
  projectId: number
  workSteps: HistoryWorkStepEntry[]
  hasMore: boolean
  nextOffset?: number
}

export function listTurnWorkSteps(params: {
  projectId: number
  agent?: Agent
  cardId?: string
  limit?: number
  offset?: number
}): Promise<ListTurnWorkStepsResponse> {
  return invoke<ListTurnWorkStepsResponse>(LIST_TURN_WORK_STEPS_COMMAND, {
    projectId: params.projectId,
    agent: params.agent ?? null,
    cardId: params.cardId ?? null,
    limit: params.limit ?? null,
    offset: params.offset ?? null,
  })
}

export function listenTeamEvents(onEvent: (event: VokiaEvent) => void): Promise<UnlistenFn> {
  return listen<VokiaEvent>(VOKIA_EVENT, (event) => onEvent(event.payload))
}

export function checkConnection(): Promise<boolean> {
  // Offline é estado, não erro: uma exceção do comando conta como falso.
  return invoke<boolean>(CHECK_CONNECTION_COMMAND).catch(() => false)
}

export function listenConnectionChanges(onOnline: () => void, onOffline: () => void): () => void {
  window.addEventListener('online', onOnline)
  window.addEventListener('offline', onOffline)
  return () => {
    window.removeEventListener('online', onOnline)
    window.removeEventListener('offline', onOffline)
  }
}
