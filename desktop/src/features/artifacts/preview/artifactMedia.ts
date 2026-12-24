import { convertFileSrc } from '@tauri-apps/api/core'

export type ArtifactMediaKind = 'video' | 'image' | 'audio' | 'pdf' | 'other'

const VIDEO_EXTS = new Set(['mp4', 'webm', 'mov', 'm4v', 'mkv', 'avi', 'ogv'])
const IMAGE_EXTS = new Set(['png', 'jpg', 'jpeg', 'gif', 'webp', 'svg', 'bmp', 'avif'])
const AUDIO_EXTS = new Set(['mp3', 'wav', 'ogg', 'm4a', 'flac', 'aac'])
const PDF_EXTS = new Set(['pdf'])

// Cópia feita pelo Vokia: o prefixo aleatório evita colisão no disco e não interessa a quem lê.
const IMPORTED_COPY_PATH = /[\\/]artifacts[\\/]\d+[\\/][^\\/]+$/
const IMPORTED_COPY_PREFIX = /^[0-9a-f]{8}-/

export function fileExtOf(filePath: string): string {
  const dot = filePath.lastIndexOf('.')
  return dot >= 0 ? filePath.slice(dot + 1).toLowerCase() : ''
}

export function mediaKindOf(filePath: string | undefined | null): ArtifactMediaKind | null {
  if (!filePath) return null
  const ext = fileExtOf(filePath)
  if (VIDEO_EXTS.has(ext)) return 'video'
  if (IMAGE_EXTS.has(ext)) return 'image'
  if (AUDIO_EXTS.has(ext)) return 'audio'
  if (PDF_EXTS.has(ext)) return 'pdf'
  return 'other'
}

// O agente lê texto e documentos; imagem, vídeo e áudio não têm o que triar.
export function isReadableFile(filePath: string | undefined | null): boolean {
  const kind = mediaKindOf(filePath)
  return kind === 'pdf' || kind === 'other'
}

export function fileUrlOf(filePath: string | undefined | null): string {
  return filePath ? convertFileSrc(filePath) : ''
}

export function fileNameOf(filePath: string | undefined | null): string {
  const raw = filePath ?? ''
  const name = raw.split(/[\\/]/).filter(Boolean).pop() ?? raw
  return IMPORTED_COPY_PATH.test(raw) ? name.replace(IMPORTED_COPY_PREFIX, '') : name
}

export function isTemporaryArtifactPath(filePath: string | undefined | null): boolean {
  if (!filePath) return false
  const normalized = filePath.replace(/\\/g, '/').toLowerCase()
  return normalized.includes('/temp/') || normalized.startsWith('/tmp/') || normalized.includes('/tmp/')
}
