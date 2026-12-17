import { invoke } from '@tauri-apps/api/core'
import type { ArtifactDocument } from '../artifacts/artifactApi'
import type { PrototypeDocument, PrototypeNode, PrototypeTokens } from './prototypeTypes'

export interface PrototypeLayerOp {
  op: 'set_text' | 'set_styles' | 'insert_layer' | 'delete_layer' | 'set_tokens'
  layerId?: string
  parentId?: string
  text?: string
  styles?: Record<string, string>
  node?: PrototypeNode
  tokens?: PrototypeTokens
}

export interface PrototypeReadResult {
  id: string
  title: string
  updatedAt: number
  tree: string
  document: PrototypeDocument
}

export function readPrototypeLayers(projectId: number, id: string, frameId?: string): Promise<PrototypeReadResult> {
  return invoke<PrototypeReadResult>('prototype_read_layers', { projectId, id, frameId })
}

export function editPrototypeLayers(
  projectId: number,
  id: string,
  frameId: string,
  operations: PrototypeLayerOp[],
  options?: { author?: string; label?: string },
): Promise<ArtifactDocument> {
  return invoke<ArtifactDocument>('prototype_edit_layers', {
    projectId,
    id,
    frameId,
    operations,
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
