import { invoke } from '@tauri-apps/api/core'
import type { ArtifactDocument } from '../artifacts/artifactApi'
import type { PrototypeTokens } from './prototypeTypes'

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
