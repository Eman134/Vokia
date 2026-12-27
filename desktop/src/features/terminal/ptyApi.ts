import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export const PTY_EXIT_EVENT = 'vokia://pty-exit'
export const PTY_SESSION_UPDATED_EVENT = 'vokia://pty-session-updated'
export const SHELL_PROVIDER_ID = 'shell'

export interface PtySpawnRequest {
  providerId: string
  model?: string
  effort?: string
  cwd?: string
  cols?: number
  rows?: number
  title?: string
  // Programa a rodar no lugar do shell do sistema; só vale com SHELL_PROVIDER_ID.
  command?: string
}

export interface PtySessionInfo {
  id: string
  providerId: string
  providerLabel: string
  model: string
  effort?: string
  command: string
  title: string
  liveTitle?: string
  cwd: string
  cols: number
  rows: number
  pid: number | null
  alive: boolean
  exitCode: number | null
  createdAt: number
  cliSessionId?: string
  resumed?: boolean
  resumable?: boolean
  // Processo fechado por ociosidade; volta sozinho ao ser usado.
  hibernated?: boolean
  keepAwake?: boolean
  canHibernate?: boolean
}

export interface SavedPtySession {
  id: string
  position: number
  providerId: string
  model: string
  effort?: string
  cwd: string
  title: string
  liveTitle?: string
  cliSessionId?: string
  cols: number
  rows: number
  createdAt: number
  updatedAt: number
}

export interface PtyWorkspaceState {
  workspaceOpen: boolean
  dockMode: boolean
  layoutMode: string
  focusedId: string | null
  zoomedId: string | null
}

export interface PtyWorkspaceStateUpdate {
  workspaceOpen?: boolean
  dockMode?: boolean
  layoutMode?: string
  focusedId?: string | null
  zoomedId?: string | null
}

export interface PtyWorkspaceSnapshot {
  state: PtyWorkspaceState
  sessions: PtySessionInfo[]
  pendingSessions: SavedPtySession[]
}

export interface PtyRestoreWorkspaceResult {
  sessions: PtySessionInfo[]
  errors: string[]
}

export interface PtyExitEvent {
  id: string
  exitCode: number | null
}

export function ptySpawn(args: PtySpawnRequest): Promise<PtySessionInfo> {
  return invoke<PtySessionInfo>('pty_spawn', { args })
}

export function ptyList(includeReplay = false): Promise<PtySessionInfo[]> {
  return invoke<PtySessionInfo[]>('pty_list', { includeReplay })
}

export function ptyLoadWorkspace(includeReplay = false): Promise<PtyWorkspaceSnapshot> {
  return invoke<PtyWorkspaceSnapshot>('pty_load_workspace', { includeReplay })
}

export function ptyRestoreWorkspace(): Promise<PtyRestoreWorkspaceResult> {
  return invoke<PtyRestoreWorkspaceResult>('pty_restore_workspace')
}

export function ptyResume(id: string, force = false): Promise<PtySessionInfo> {
  return invoke<PtySessionInfo>('pty_resume', { id, force })
}

export function ptySaveWorkspaceState(state: PtyWorkspaceStateUpdate): Promise<PtyWorkspaceState> {
  return invoke<PtyWorkspaceState>('pty_save_workspace_state', { state })
}

export function ptySetSessionTitle(id: string, title: string): Promise<void> {
  return invoke<void>('pty_set_session_title', { id, title })
}

export function ptySetKeepAwake(id: string, keepAwake: boolean): Promise<PtySessionInfo> {
  return invoke<PtySessionInfo>('pty_set_keep_awake', { id, keepAwake })
}

export function ptyReorderSessions(orderedIds: string[]): Promise<void> {
  return invoke<void>('pty_reorder_sessions', { orderedIds })
}

export function ptyWrite(id: string, data: string): Promise<void> {
  return invoke<void>('pty_write', { id, data })
}

export function ptyResize(id: string, cols: number, rows: number): Promise<void> {
  return invoke<void>('pty_resize', { id, cols, rows })
}

export function ptyKill(id: string): Promise<void> {
  return invoke<void>('pty_kill', { id })
}

export function listenPtyExit(handler: (event: PtyExitEvent) => void): Promise<UnlistenFn> {
  return listen<PtyExitEvent>(PTY_EXIT_EVENT, (ev) => handler(ev.payload))
}

export function listenPtySessionUpdated(handler: (event: PtySessionInfo) => void): Promise<UnlistenFn> {
  return listen<PtySessionInfo>(PTY_SESSION_UPDATED_EVENT, (ev) => handler(ev.payload))
}
