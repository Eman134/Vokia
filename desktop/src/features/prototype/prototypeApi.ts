import { invoke } from '@tauri-apps/api/core'
import type { ArtifactDocument } from '../artifacts/artifactApi'
import type { PrototypeComment } from './prototypeTypes'

export function putPrototypeFrame(
  projectId: number,
  id: string,
  frame: {
    frameId: string
    title: string
    width?: number
    height?: number
    x?: number
    y?: number
    html?: string
    device?: string
  },
): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>('prototype_put_frame', {
    projectId,
    id,
    ...frame,
  })
}

export function deletePrototypeFrame(
  projectId: number,
  id: string,
  frameId: string,
): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>('prototype_delete_frame', {
    projectId,
    id,
    frameId,
  })
}

export interface PrototypeCommentsResult {
  id: string
  comments: PrototypeComment[]
}

export function commentOnPrototype(
  projectId: number,
  id: string,
  change: { action: 'add' | 'resolve' | 'reopen' | 'delete'; frameId?: string; selector?: string; text?: string; commentId?: string },
): Promise<PrototypeCommentsResult> {
  return invoke<PrototypeCommentsResult>('prototype_comment', { projectId, id, ...change })
}

export function putPrototypeAsset(projectId: number, id: string, name: string, dataUri: string | null): Promise<{ assets: string[] }> {
  return invoke<{ assets: string[] }>('prototype_put_asset', { projectId, id, name, dataUri, remove: dataUri === null })
}

export function exportPrototype(projectId: number, id: string, dir: string): Promise<{ dir: string; files: string[] }> {
  return invoke<{ dir: string; files: string[] }>('prototype_export', { projectId, id, dir })
}

export interface PrototypeTurn {
  versionId: number
  prompt: string | null
  response: string | null
}

export function listPrototypeTurns(projectId: number, id: string): Promise<PrototypeTurn[]> {
  return invoke<PrototypeTurn[]>('prototype_turns', { projectId, id })
}

export function undoPrototypeTurn(projectId: number, id: string, agent: string): Promise<{ restoredVersionId: number; label: string }> {
  return invoke<{ restoredVersionId: number; label: string }>('prototype_undo_turn', { projectId, id, agent })
}
