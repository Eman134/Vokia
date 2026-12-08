import { invoke } from '@tauri-apps/api/core'
import { listen, type UnlistenFn } from '@tauri-apps/api/event'

export const PTY_OUTPUT_EVENT = 'vokia://pty-output'
export const PTY_EXIT_EVENT = 'vokia://pty-exit'

export interface PtySpawnRequest {
  providerId: string
  model?: string
  effort?: string
  cwd?: string
  cols?: number
  rows?: number
  title?: string
}

export interface PtySessionInfo {
  id: string
  providerId: string
  providerLabel: string
  model: string
  command: string
  title: string
  cwd: string
  cols: number
  rows: number
  pid: number | null
  alive: boolean
  exitCode: number | null
  createdAt: number
  replayBase64?: string
}

export interface PtyOutputEvent {
  id: string
  dataBase64: string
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

export function ptyWrite(id: string, data: string): Promise<void> {
  return invoke<void>('pty_write', { id, data })
}

export function ptyResize(id: string, cols: number, rows: number): Promise<void> {
  return invoke<void>('pty_resize', { id, cols, rows })
}

export function ptyKill(id: string): Promise<void> {
  return invoke<void>('pty_kill', { id })
}

export function listenPtyOutput(handler: (event: PtyOutputEvent) => void): Promise<UnlistenFn> {
  return listen<PtyOutputEvent>(PTY_OUTPUT_EVENT, (ev) => handler(ev.payload))
}

export function listenPtyExit(handler: (event: PtyExitEvent) => void): Promise<UnlistenFn> {
  return listen<PtyExitEvent>(PTY_EXIT_EVENT, (ev) => handler(ev.payload))
}

export function decodeBase64Bytes(base64: string): Uint8Array {
  const binary = atob(base64)
  const bytes = new Uint8Array(binary.length)
  for (let i = 0; i < binary.length; i += 1) {
    bytes[i] = binary.charCodeAt(i)
  }
  return bytes
}
