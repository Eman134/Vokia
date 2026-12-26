import { fileUrlToPath, isImageAttachmentPath, normalizePathKey, type Attachment } from './attachmentBlock'

const MAX_VISUAL_PREVIEWS = 6
const MD_IMAGE_OR_LINK_RE = /!?\[[^\]]*\]\(([^)\s]+)\)/g
const PATH_TOKEN_RE = /(?:file:\/\/(?:localhost\/|\/)?|[A-Za-z]:[\\/]|\/|\b[\w.-]+[\\/])[^\s`"'<>()]+\.(?:png|jpe?g|webp|gif|svg)/gi
const INTERNAL_PREVIEW_DIR_RE = /(?:^|\/)prototype-inspections(?:\/|$)/i

function isInternalInspectionPath(path: string): boolean {
  return INTERNAL_PREVIEW_DIR_RE.test(path.replace(/\\/g, '/'))
}

function normalizeFilePath(raw: string, projectPath?: string): string {
  const withoutScheme = fileUrlToPath(raw.trim())
  const cleaned = withoutScheme.replace(/^[`'"]+|[`'",;:.)]+$/g, '')
  if (!cleaned) return ''
  const isAbs = /^[A-Za-z]:[\\/]/.test(cleaned) || cleaned.startsWith('/')
  if (isAbs || !projectPath) return cleaned
  const base = projectPath.replace(/[\\/]+$/, '')
  return `${base}/${cleaned.replace(/^[\\/]+/, '')}`
}

function fileNameOf(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).pop() ?? path
}

/**
 * Extrai caminhos de imagens citados ou manipulados por qualquer agente para renderizar
 * miniaturas compactas e clicáveis na conversa.
 */
export function extractAgentVisualPreviews(
  text: string,
  steps: readonly { target?: string }[] | undefined,
  projectPath?: string,
  alreadyShown: readonly Attachment[] = [],
): Attachment[] {
  const seen = new Set(alreadyShown.map((a) => normalizePathKey(a.path)))
  const results: Attachment[] = []

  const pushCandidate = (raw: string): void => {
    if (results.length >= MAX_VISUAL_PREVIEWS) return
    const resolved = normalizeFilePath(raw, projectPath)
    if (!resolved || !isImageAttachmentPath(resolved) || isInternalInspectionPath(resolved)) return
    const key = normalizePathKey(resolved)
    if (seen.has(key)) return
    seen.add(key)
    results.push({
      name: fileNameOf(resolved),
      label: 'imagem',
      size: '',
      path: resolved,
    })
  }

  for (const match of text.matchAll(MD_IMAGE_OR_LINK_RE)) {
    if (match[1]) pushCandidate(match[1])
  }
  for (const match of text.matchAll(PATH_TOKEN_RE)) {
    if (match[0]) pushCandidate(match[0])
  }
  if (steps) {
    for (const step of steps) {
      if (step.target) {
        for (const match of step.target.matchAll(PATH_TOKEN_RE)) pushCandidate(match[0])
        if (isImageAttachmentPath(step.target)) pushCandidate(step.target)
      }
    }
  }

  return results
}
