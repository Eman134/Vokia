import { invoke } from '@tauri-apps/api/core'
import type { Agent } from '../team/events'
import type { BacklogItem } from '../backlog/backlogTypes'

export interface QuickRunRecord {
  id: string
  projectId: number
  prompt: string
  agent: string
  providerId: string | null
  model: string | null
  worktreePath: string | null
  branch: string | null
  baseRef: string | null
  status: string
  promotedCardId: string | null
  createdAt: number
  updatedAt: number
}

export interface QuickRunStartArgs {
  projectId: number
  prompt: string
  agent?: Agent | null
  providerId?: string | null
  model?: string | null
  isolateWorktree: boolean
}

export interface QuickRunStartResult {
  quickRun: QuickRunRecord
  outcome: unknown
}

export function startQuickRun(args: QuickRunStartArgs): Promise<QuickRunStartResult> {
  return invoke<QuickRunStartResult>('quick_run_start', { args })
}

export function listQuickRuns(projectId: number): Promise<QuickRunRecord[]> {
  return invoke<QuickRunRecord[]>('quick_run_list', { args: { projectId } })
}

export function promoteQuickRun(projectId: number, quickId: string): Promise<BacklogItem> {
  return invoke<BacklogItem>('quick_run_promote', { args: { projectId, quickId } })
}

export function discardQuickRun(projectId: number, quickId: string): Promise<void> {
  return invoke<void>('quick_run_discard', { args: { projectId, quickId } })
}

export function mergeQuickRun(projectId: number, quickId: string): Promise<void> {
  return invoke<void>('quick_run_merge', { args: { projectId, quickId } })
}
