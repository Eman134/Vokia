import { invoke } from '@tauri-apps/api/core'
import type { TurnActivity } from '../../team/events'

export interface EphemeralMember {
  projectId?: number | null
  agentId: string
  agentName?: string | null
  avatar?: string | null
}

export interface EphemeralRoom {
  id: string
  kind: 'chat' | 'channel'
  title: string
  projectId: number | null
  members: EphemeralMember[]
  instructions: string
  autoCleanupHours: number | null
  createdAt: number
  lastActivityAt: number
  isTemporary: boolean
  providerId: string | null
  model: string | null
  reasoningEffort?: string | null
  isConcluded?: boolean
}

export interface EphemeralMessage {
  id: number
  roomId: string
  fromAgent: string
  toAgent: string
  text: string
  activity: string | null
  usage: string | null
  createdAt: number
}

export const EPHEMERAL_USER_MESSAGE_EVENT = 'ephemeral:user-message'
export const EPHEMERAL_ASSISTANT_MESSAGE_EVENT = 'ephemeral:assistant-message'
export const EPHEMERAL_TURN_AGENT_EVENT = 'ephemeral:turn-agent'
export const EPHEMERAL_ACTIVITY_EVENT = 'ephemeral:activity'
export const EPHEMERAL_BRANCH_FINISHED_EVENT = 'ephemeral:branch-finished'
export const EPHEMERAL_TURN_FINISHED_EVENT = 'ephemeral:turn-finished'
export const EPHEMERAL_ROOM_RENAMED_EVENT = 'ephemeral:room-renamed'

export interface EphemeralRoomRenamedEvent {
  roomId: string
  title: string
}

export interface EphemeralUserMessageEvent {
  roomId: string
  userMessage: EphemeralMessage
}

export interface EphemeralAssistantMessageEvent {
  roomId: string
  assistantMessage: EphemeralMessage
}

export interface EphemeralTurnAgentEvent {
  roomId: string
  agentId: string
  agentName: string
  providerId: string | null
  model: string | null
  reasoningEffort?: string | null
  // Um dos agentes que trabalham ao mesmo tempo na thread; não toma o lugar de quem delegou.
  branch: boolean
}

export interface EphemeralActivityEvent {
  roomId: string
  agentId: string
  agentName: string
  activity: TurnActivity
}

export interface EphemeralBranchFinishedEvent {
  roomId: string
  agentId: string
}

export interface EphemeralTurnFinishedEvent {
  roomId: string
  turnId?: string | null
  error: string | null
  interrupted: EphemeralRuntimeTurn | null
}

export interface EphemeralRuntimeTurn {
  roomId: string
  turnId?: string | null
  text: string
  cwdOverride: string | null
  executionMode: string | null
  agentId: string | null
  agentName: string | null
  providerId: string | null
  model: string | null
  startedAt: number
}

export interface EphemeralTurnResult {
  turnId?: string | null
  userMessage: EphemeralMessage
  assistantMessage: EphemeralMessage | null
  error: string | null
  roomTitle?: string | null
}

export interface SteerEphemeralResult {
  delivered: boolean
  targetAgentId: string | null
  targetAgentName: string | null
  userMessage: EphemeralMessage | null
}

export interface NewEphemeralRoom {
  kind: 'chat' | 'channel'
  title: string
  projectId?: number | null
  members: EphemeralMember[]
  instructions?: string
  autoCleanupHours?: number | null
  isTemporary?: boolean
  providerId?: string | null
  model?: string | null
  reasoningEffort?: string | null
}

export interface PromoteEphemeralResult {
  projectId: number
  mode: string
  channelId: number | null
  itemId: string | null
}

export interface GlobalActiveThread {
  projectId: number
  projectName: string
  projectColor: string | null
  projectSymbol: string
  itemId: string
  publicId: string | null
  title: string
  column: string
  statusGroup: 'in-progress' | 'in-review' | 'ready' | 'backlog' | 'done'
  activeAgent: string
  lastMessagePreview: string
  lastActivityAt: number
  messageCount: number
}

export function listGlobalActiveThreads(): Promise<GlobalActiveThread[]> {
  return invoke('list_global_active_threads')
}

export function listEphemeralRooms(): Promise<EphemeralRoom[]> {
  return invoke('list_ephemeral_rooms')
}

export function createEphemeralRoom(draft: NewEphemeralRoom): Promise<EphemeralRoom> {
  return invoke('create_ephemeral_room', { draft })
}

export function saveEphemeralRoom(roomId: string): Promise<EphemeralRoom> {
  return invoke('save_ephemeral_room', { roomId })
}

export function setEphemeralRoomTemporary(
  roomId: string,
  isTemporary: boolean,
  autoCleanupHours: number | null = null,
): Promise<EphemeralRoom> {
  return invoke('set_ephemeral_room_temporary', { roomId, isTemporary, autoCleanupHours })
}

export function setEphemeralRoomConcluded(roomId: string, concluded: boolean): Promise<EphemeralRoom> {
  return invoke('set_ephemeral_room_concluded', { roomId, concluded })
}

export function listPinnedThreads(): Promise<string[]> {
  return invoke('list_pinned_threads')
}

export function setThreadPinned(key: string, pinned: boolean): Promise<string[]> {
  return invoke('set_thread_pinned', { key, pinned })
}

export function updateEphemeralRoomModel(
  roomId: string,
  providerId: string | null,
  model: string | null,
  reasoningEffort: string | null = null,
): Promise<EphemeralRoom> {
  return invoke('update_ephemeral_room_model', { roomId, providerId, model, reasoningEffort })
}

export function updateEphemeralRoomMembers(
  roomId: string,
  kind: 'chat' | 'channel',
  members: EphemeralMember[],
  providerId: string | null,
  model: string | null,
  reasoningEffort: string | null = null,
): Promise<EphemeralRoom> {
  return invoke('update_ephemeral_room_members', {
    roomId,
    kind,
    members,
    providerId,
    model,
    reasoningEffort,
  })
}

export function updateEphemeralRoomProject(
  roomId: string,
  projectId: number | null,
): Promise<EphemeralRoom> {
  return invoke('update_ephemeral_room_project', { roomId, projectId })
}

export function renameEphemeralRoom(
  roomId: string,
  title: string,
): Promise<EphemeralRoom> {
  return invoke('rename_ephemeral_room', { roomId, title })
}

export function listEphemeralMessages(
  roomId: string,
  limit = 200,
): Promise<EphemeralMessage[]> {
  return invoke('list_ephemeral_messages', { roomId, limit })
}

export interface EphemeralTurnOptions {
  cwdOverride?: string | null
  executionMode?: string | null
}

export function sendEphemeralTurn(
  roomId: string,
  text: string,
  options?: EphemeralTurnOptions,
): Promise<EphemeralTurnResult> {
  return invoke('send_ephemeral_turn', {
    roomId,
    text,
    cwdOverride: options?.cwdOverride ?? null,
    executionMode: options?.executionMode ?? null,
  })
}

export function steerEphemeralTurn(
  roomId: string,
  text: string,
): Promise<SteerEphemeralResult> {
  return invoke('steer_ephemeral_turn', { roomId, text })
}

export function stopEphemeralTurn(roomId: string): Promise<boolean> {
  return invoke('stop_ephemeral_turn', { roomId })
}

export function listActiveEphemeralTurns(): Promise<EphemeralRuntimeTurn[]> {
  return invoke('list_active_ephemeral_turns')
}

export function listInterruptedEphemeralTurns(): Promise<EphemeralRuntimeTurn[]> {
  return invoke('list_interrupted_ephemeral_turns')
}

export function listEphemeralRoomErrors(): Promise<{ roomId: string; message: string }[]> {
  return invoke('list_ephemeral_room_errors')
}

export function setEphemeralRoomError(roomId: string, message: string | null): Promise<void> {
  return invoke('set_ephemeral_room_error', { roomId, message })
}

export function resumeEphemeralTurn(roomId: string): Promise<EphemeralTurnResult> {
  return invoke('resume_ephemeral_turn', { roomId })
}

export function discardEphemeralInterruptedTurn(roomId: string): Promise<boolean> {
  return invoke('discard_ephemeral_interrupted_turn', { roomId })
}

export function discardEphemeralRoom(roomId: string): Promise<boolean> {
  return invoke('discard_ephemeral_room', { roomId })
}

export function clearEphemeralMessages(roomId: string): Promise<void> {
  return invoke('clear_ephemeral_messages', { roomId })
}

export function promoteEphemeralRoom(
  roomId: string,
  targetProjectId: number,
  mode: 'channel' | 'task',
  name: string,
): Promise<PromoteEphemeralResult> {
  return invoke('promote_ephemeral_room', { roomId, targetProjectId, mode, name })
}
