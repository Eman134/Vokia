import { invoke } from '@tauri-apps/api/core'
import { reactive } from 'vue'

export interface TurnCheckpoint {
  refName: string
  cardId: string
  turn: number
  commit: string
  label: string
  createdAt: number
}

export interface TurnCheckpointPreview {
  refName: string
  filesCount: number
  agentBusy: boolean
  busyAgent: string | null
}

export interface TurnCheckpointRestore {
  restoredRef: string
  backupRef: string | null
}

const cache = reactive<Record<string, TurnCheckpoint[]>>({})
const inflight = new Map<string, Promise<TurnCheckpoint[]>>()

function cacheKey(projectId: number, cardId: string): string {
  return `${projectId}:${cardId}`
}

export function cachedTurnCheckpoints(projectId: number, cardId: string): TurnCheckpoint[] {
  return cache[cacheKey(projectId, cardId)] ?? []
}

export async function loadTurnCheckpoints(
  projectId: number,
  cardId: string,
  force = false,
): Promise<TurnCheckpoint[]> {
  const key = cacheKey(projectId, cardId)
  if (!force && cache[key]) {
    return cache[key]
  }
  const existing = inflight.get(key)
  if (existing) {
    return existing
  }
  const promise = invoke<TurnCheckpoint[]>('list_turn_checkpoints', { projectId, cardId })
    .then((items) => {
      cache[key] = items
      return items
    })
    .catch(() => cache[key] ?? [])
    .finally(() => {
      inflight.delete(key)
    })
  inflight.set(key, promise)
  return promise
}

export function previewTurnCheckpoint(
  projectId: number,
  refName: string,
  cardId?: string,
): Promise<TurnCheckpointPreview> {
  return invoke<TurnCheckpointPreview>('preview_turn_checkpoint', {
    projectId,
    refName,
    cardId: cardId ?? null,
  })
}

export async function restoreTurnCheckpoint(
  projectId: number,
  refName: string,
  cardId?: string,
): Promise<TurnCheckpointRestore> {
  const result = await invoke<TurnCheckpointRestore>('restore_turn_checkpoint', {
    projectId,
    refName,
    cardId: cardId ?? null,
  })
  if (cardId) {
    await loadTurnCheckpoints(projectId, cardId, true)
  }
  return result
}

export function diffTurnCheckpoints(
  projectId: number,
  fromRef: string,
  toRef?: string,
  cardId?: string,
): Promise<string> {
  return invoke<string>('diff_turn_checkpoints', {
    projectId,
    fromRef,
    toRef: toRef ?? null,
    cardId: cardId ?? null,
  })
}
