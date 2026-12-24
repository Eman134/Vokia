import { invoke } from '@tauri-apps/api/core'
import { formatSize, BYTES_PER_MB } from './attachmentBlock'

const PICK_ATTACHMENT_FILES_COMMAND = 'pick_attachment_files'
const SAVE_ATTACHMENT_FILES_COMMAND = 'save_attachment_files'
const SAVE_ATTACHMENT_BYTES_COMMAND = 'save_attachment_bytes'
const DISCARD_ATTACHMENT_COMMAND = 'discard_attachment'
const READ_ATTACHMENT_PREVIEW_COMMAND = 'read_attachment_preview'
const PROJECT_HEADER = 'x-vokia-project'
const NAME_HEADER = 'x-vokia-name'
export const PASTED_IMAGE_NAME = 'imagem-colada.png'
// Igual a ATTACHMENT_MAX_BYTES do Rust: recusar antes de ler evita carregar na memória um arquivo que o backend rejeitaria.
export const ATTACHMENT_MAX_BYTES = 20_971_520

export type AttachmentKind = 'image' | 'pdf' | 'file'

export interface Attachment {
  id: string
  name: string
  kind: AttachmentKind
  size: number
  path: string
}

export function pickAttachmentFiles(): Promise<string[]> {
  return invoke<string[]>(PICK_ATTACHMENT_FILES_COMMAND)
}

export function saveAttachmentFiles(projectId: number, paths: string[]): Promise<Attachment[]> {
  return invoke<Attachment[]>(SAVE_ATTACHMENT_FILES_COMMAND, { projectId, paths })
}

// Os bytes vão crus no corpo do IPC; projeto e nome viajam nos cabeçalhos.
export async function invokeUpload<T>(command: string, projectId: number, name: string, file: File): Promise<T> {
  return invoke<T>(command, await file.arrayBuffer(), {
    headers: { [PROJECT_HEADER]: String(projectId), [NAME_HEADER]: encodeURIComponent(name) },
  })
}

export async function saveAttachmentBytes(projectId: number, file: File): Promise<Attachment> {
  const name = file.name === '' ? PASTED_IMAGE_NAME : file.name
  if (file.size > ATTACHMENT_MAX_BYTES) {
    return Promise.reject(
      `O arquivo "${name}" tem ${formatSize(file.size)} e passa do limite de ${ATTACHMENT_MAX_BYTES / BYTES_PER_MB} MB por anexo.`,
    )
  }
  return invokeUpload<Attachment>(SAVE_ATTACHMENT_BYTES_COMMAND, projectId, name, file)
}

export function discardAttachment(projectId: number, id: string): Promise<void> {
  return invoke<void>(DISCARD_ATTACHMENT_COMMAND, { projectId, id })
}

const previewCache = new Map<string, Promise<string | null>>()

/** Carrega data URL base64 de uma imagem na pasta de anexos com cache em memória. */
export function loadAttachmentPreview(path: string): Promise<string | null> {
  const cached = previewCache.get(path)
  if (cached) return cached
  const pending = invoke<string>(READ_ATTACHMENT_PREVIEW_COMMAND, { path }).catch(() => null)
  previewCache.set(path, pending)
  return pending
}
