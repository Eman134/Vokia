export interface FileNameParts {
  stem: string
  ext: string
}

export interface ChangedFilePathParts extends FileNameParts {
  dir: string
}

export interface FileIconSpec {
  path: string
  colorClass: string
}

const ICON_CODE = 'M5.5 4.5 2.5 8l3 3.5M10.5 4.5 13.5 8l-3 3.5M8.8 3.5 7.2 12.5'
const ICON_WEB = 'M8 2.2a5.8 5.8 0 1 0 0 11.6 5.8 5.8 0 0 0 0-11.6zM2.5 8h11M8 2.2c1.8 1.6 1.8 10 0 11.6M8 2.2c-1.8 1.6-1.8 10 0 11.6'
const ICON_BRACES = 'M5.5 3C4 3 3.8 4 3.8 5.2v1.4c0 .8-.6 1.4-1.3 1.4.7 0 1.3.6 1.3 1.4v1.4C3.8 12 4 13 5.5 13M10.5 3c1.5 0 1.7 1 1.7 2.2v1.4c0 .8.6 1.4 1.3 1.4-.7 0-1.3.6-1.3 1.4v1.4c0 1.2-.2 2.2-1.7 2.2'
const ICON_DOC = 'M4 2.5h5l3 3V13a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1zM9 2.5v3h3M5.5 8h5M5.5 10.5h3.5'
const ICON_PDF = 'M4 2.5h5l3 3V13a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1zM9 2.5v3h3M5.5 9.2c1.2-2 2.2-2.2 2.6-.2.4 1.8 2 1.6 2.5-.1'
const ICON_SLIDE = 'M2.5 3.5h11v7.5h-11zM8 11v2.5M5.5 13.5h5M5.5 6.5h5M5.5 8.5h3'
const ICON_TABLE = 'M2.5 3.5h11v9h-11zM2.5 6.8h11M2.5 9.8h11M6.5 3.5v9'
const ICON_IMAGE = 'M2.5 3.5h11v9h-11zM5.2 6.2a1 1 0 1 0 0 .1M3.5 11.5l3-3 2 2 2-2.5 2.5 3.5'
const ICON_MEDIA = 'M3.5 3.5h9v9h-9zM6.8 6l3.4 2-3.4 2z'
const ICON_DEFAULT = 'M4 2.5h5l3 3V13a1 1 0 0 1-1 1H4a1 1 0 0 1-1-1V3.5a1 1 0 0 1 1-1zM9 2.5v3h3'

export function fileBasename(pathOrName: string): string {
  const slash = Math.max(pathOrName.lastIndexOf('/'), pathOrName.lastIndexOf('\\'))
  return slash === -1 ? pathOrName : pathOrName.slice(slash + 1)
}

export function splitFileName(pathOrName: string): FileNameParts {
  const name = fileBasename(pathOrName)
  const dot = name.lastIndexOf('.')
  if (dot <= 0 || dot === name.length - 1) {
    return { stem: name, ext: '' }
  }
  return {
    stem: name.slice(0, dot),
    ext: name.slice(dot),
  }
}

/** Split a relative file path into filename stem/ext and a compact directory label. */
export function splitChangedFilePath(path: string, maxDirSegments = 2): ChangedFilePathParts {
  const { stem, ext } = splitFileName(path)
  const slash = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))
  if (slash <= 0) {
    return { stem, ext, dir: '' }
  }
  const segments = path.slice(0, slash).split(/[/\\]+/).filter(Boolean)
  if (segments.length <= maxDirSegments) {
    return { stem, ext, dir: segments.join('/') }
  }
  return {
    stem,
    ext,
    dir: `…/${segments.slice(-maxDirSegments).join('/')}`,
  }
}

export function fileIconSpec(pathOrName: string): FileIconSpec {
  const name = fileBasename(pathOrName).toLowerCase()
  const dot = name.lastIndexOf('.')
  const ext = dot > 0 ? name.slice(dot + 1) : ''

  if (ext === 'pdf') return { path: ICON_PDF, colorClass: 'text-danger' }
  if (ext === 'pps' || ext === 'pptx' || ext === 'ppt' || ext === 'key') {
    return { path: ICON_SLIDE, colorClass: 'text-feature-orange' }
  }
  if (ext === 'doc' || ext === 'docx' || ext === 'odt' || ext === 'rtf') {
    return { path: ICON_DOC, colorClass: 'text-feature-blue' }
  }
  if (ext === 'xls' || ext === 'xlsx' || ext === 'csv') {
    return { path: ICON_TABLE, colorClass: 'text-feature-green' }
  }
  if (ext === 'png' || ext === 'jpg' || ext === 'jpeg' || ext === 'webp' || ext === 'gif' || ext === 'svg' || ext === 'ico') {
    return { path: ICON_IMAGE, colorClass: 'text-project-pink' }
  }
  if (ext === 'mp4' || ext === 'webm' || ext === 'mov' || ext === 'mp3' || ext === 'wav' || ext === 'ogg' || ext === 'opus') {
    return { path: ICON_MEDIA, colorClass: 'text-project-purple' }
  }
  if (ext === 'html' || ext === 'htm' || ext === 'xhtml') {
    return { path: ICON_WEB, colorClass: 'text-feature-orange' }
  }
  if (ext === 'css' || ext === 'scss') {
    return { path: ICON_CODE, colorClass: 'text-feature-blue' }
  }
  if (ext === 'ts' || ext === 'tsx') {
    return { path: ICON_CODE, colorClass: 'text-feature-blue' }
  }
  if (ext === 'js' || ext === 'jsx' || ext === 'mjs' || ext === 'cjs') {
    return { path: ICON_CODE, colorClass: 'text-project-yellow' }
  }
  if (ext === 'vue') {
    return { path: ICON_CODE, colorClass: 'text-feature-green' }
  }
  if (ext === 'rs' || ext === 'py' || ext === 'go' || ext === 'java' || ext === 'kt' || ext === 'cs' || ext === 'c' || ext === 'cpp') {
    return { path: ICON_CODE, colorClass: 'text-feature-purple' }
  }
  if (ext === 'json' || ext === 'yaml' || ext === 'yml' || ext === 'toml' || name.startsWith('.env')) {
    return { path: ICON_BRACES, colorClass: 'text-project-yellow' }
  }
  if (ext === 'md' || ext === 'mdx' || ext === 'txt' || ext === 'log') {
    return { path: ICON_DOC, colorClass: 'text-ink' }
  }
  return { path: ICON_DEFAULT, colorClass: 'text-muted' }
}

export function attachFileDragPreview(
  event: DragEvent,
  relativePath: string,
  absolutePath: string,
): void {
  if (!event.dataTransfer) return
  event.dataTransfer.effectAllowed = 'copy'
  event.dataTransfer.setData(
    'application/x-vokia-file',
    JSON.stringify({ relativePath, absolutePath }),
  )
  event.dataTransfer.setData('text/plain', relativePath)

  const parts = splitFileName(relativePath)
  const spec = fileIconSpec(relativePath)
  const ghost = document.createElement('div')
  ghost.style.position = 'fixed'
  ghost.style.top = '-9999px'
  ghost.style.left = '-9999px'
  ghost.style.zIndex = '9999'
  ghost.style.display = 'inline-flex'
  ghost.style.alignItems = 'center'
  ghost.style.gap = '6px'
  ghost.style.maxWidth = '240px'
  ghost.style.padding = '6px 10px'
  ghost.style.borderRadius = '8px'
  ghost.style.border = '1px solid var(--color-ink-pen, #2f4f9e)'
  ghost.style.background = 'var(--color-surface, #fffdf9)'
  ghost.style.color = 'var(--color-ink, #1c1c21)'
  ghost.style.boxShadow = '0 6px 18px rgba(0,0,0,0.16)'
  ghost.style.fontFamily = 'var(--font-mono, monospace)'
  ghost.style.fontSize = '12px'
  ghost.style.fontWeight = '600'
  ghost.style.pointerEvents = 'none'

  const svg = document.createElementNS('http://www.w3.org/2000/svg', 'svg')
  svg.setAttribute('viewBox', '0 0 16 16')
  svg.setAttribute('width', '14')
  svg.setAttribute('height', '14')
  svg.setAttribute('fill', 'none')
  svg.setAttribute('stroke', 'currentColor')
  svg.setAttribute('stroke-width', '1.5')
  svg.setAttribute('stroke-linecap', 'round')
  svg.setAttribute('stroke-linejoin', 'round')
  svg.style.flexShrink = '0'
  svg.className.baseVal = spec.colorClass
  const p = document.createElementNS('http://www.w3.org/2000/svg', 'path')
  p.setAttribute('d', spec.path)
  svg.appendChild(p)

  const label = document.createElement('span')
  label.style.overflow = 'hidden'
  label.style.textOverflow = 'ellipsis'
  label.style.whiteSpace = 'nowrap'
  label.textContent = `${parts.stem}${parts.ext}`

  ghost.appendChild(svg)
  ghost.appendChild(label)
  document.body.appendChild(ghost)
  event.dataTransfer.setDragImage(ghost, 14, 16)
  requestAnimationFrame(() => {
    ghost.remove()
  })
}
