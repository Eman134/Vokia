import { invoke } from '@tauri-apps/api/core'
import type { ArtifactDocument } from '../artifacts/artifactApi'
import type { PrototypeComment, PrototypeTokens } from './prototypeTypes'

export function setPrototypeTokens(
  projectId: number,
  id: string,
  frameId: string,
  tokens: PrototypeTokens,
  options?: { author?: string; label?: string },
): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>('prototype_edit_layers', {
    projectId,
    id,
    frameId,
    operations: [{ op: 'set_tokens', tokens }],
    author: options?.author,
    label: options?.label,
  })
}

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

export function exportPrototype(projectId: number, id: string): Promise<{ dir: string; files: string[] }> {
  return invoke<{ dir: string; files: string[] }>('prototype_export', { projectId, id })
}

export function undoPrototypeTurn(projectId: number, id: string, agent: string): Promise<{ restoredVersionId: number; label: string }> {
  return invoke<{ restoredVersionId: number; label: string }>('prototype_undo_turn', { projectId, id, agent })
}
