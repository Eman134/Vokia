import { fileExtOf, mediaKindOf } from '../../artifacts/preview/artifactMedia'
import type { WorkspaceFileContent } from '../workspaceTreeApi'

export type PreviewKind = 'pdf' | 'video' | 'audio' | 'image' | 'html' | 'markdown' | 'document'
export type EditorTabMode = 'preview' | 'file' | 'diff'

const MARKDOWN_EXTS = new Set(['md', 'mdx', 'markdown'])
const HTML_EXTS = new Set(['html', 'htm', 'xhtml'])
const EXTRA_AUDIO_EXTS = new Set(['opus'])
const EXTRA_IMAGE_EXTS = new Set(['ico', 'svg'])

export function previewKindOf(path: string | null, data: WorkspaceFileContent | null): PreviewKind | null {
  if (!path) return null
  const media = mediaKindOf(path)
  if (media === 'pdf' || media === 'video' || media === 'audio' || media === 'image') return media
  const ext = fileExtOf(path)
  if (EXTRA_AUDIO_EXTS.has(ext)) return 'audio'
  if (EXTRA_IMAGE_EXTS.has(ext)) return 'image'
  if (HTML_EXTS.has(ext)) return 'html'
  if (MARKDOWN_EXTS.has(ext)) return 'markdown'
  return data?.previewMarkdown ? 'document' : null
}
