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
// Siglas desenhadas em traço, sem moldura, para continuarem legíveis a 13px.
const LETTER_S = 'M14 5.8c-.6-1.3-4-1.500-4 .5 0 2.100 4.200 1.300 4.200 3.600 0 2.100-3.700 2.100-4.400.4'
const ICON_TS = `M1.5 4.500h5.500M4.200 4.500V12${LETTER_S}`
const ICON_JS = `M6.200 4.500v5.400c0 2.600-3.300 2.700-4.200.9${LETTER_S}`
const ICON_PYTHON = 'M2 12V4.500h2.600a2.200 2.200 0 0 1 0 4.400H2M9 4.500 11.700 8.500l2.700-4M11.700 8.500V12'
const ICON_RUST = 'M8 5.800a2.200 2.200 0 1 0 0 4.400 2.200 2.200 0 0 0 0-4.400zM8 1.500v2.200M8 12.300v2.200M1.500 8h2.200M12.300 8h2.200M3.400 3.400 5 5M11 11l1.600 1.600M12.600 3.400 11 5M5 11l-1.600 1.600'
const ICON_VUE = 'M1.500 3h3.200L8 8.800 11.300 3h3.200L8 14zM4.700 3h2L8 5.300 9.300 3h2'
const ICON_STYLE = 'M6.500 2.500 5 13.500M11 2.500 9.500 13.500M3 6h10.500M2.500 10H13'
const ICON_MARKDOWN = 'M1.500 11.500v-7l2.800 3.500L7 4.500v7M11.800 4.500v7M9.500 9.200l2.300 2.300 2.300-2.300'
const ICON_SHELL = 'M2 3h12v10H2zM4.500 6l2 2-2 2M8.500 10.500h3'
const ICON_CONFIG = 'M2.500 4.500h6M11.500 4.500h2M2.500 11.500h2M7.500 11.500h6M10 3v3M6 10v3'
const ICON_LOCK = 'M3.500 7h9v6.500h-9zM5.500 7V5a2.500 2.500 0 0 1 5 0v2'
const ICON_GIT = 'M5 5.500v5M5 3a1.200 1.200 0 1 0 0 2.400A1.200 1.200 0 0 0 5 3zM5 10.600a1.200 1.200 0 1 0 0 2.400 1.200 1.200 0 0 0 0-2.400zM11 3a1.200 1.200 0 1 0 0 2.400A1.200 1.200 0 0 0 11 3zM11 5.500c0 3-6 2-6 5'
const ICON_WEB = ICON_CODE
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
  if (name.endsWith('.lock') || name === 'package-lock.json' || name === 'pnpm-lock.yaml') return { path: ICON_LOCK, colorClass: 'text-muted' }
  if (name.startsWith('.git')) return { path: ICON_GIT, colorClass: 'text-project-orange' }
  if (name.startsWith('.env')) return { path: ICON_CONFIG, colorClass: 'text-project-yellow' }
  if (ext === 'html' || ext === 'htm' || ext === 'xhtml') {
    return { path: ICON_WEB, colorClass: 'text-feature-orange' }
  }
  if (ext === 'css' || ext === 'scss') {
    return { path: ICON_STYLE, colorClass: 'text-project-indigo' }
  }
  if (ext === 'ts' || ext === 'tsx') {
    return { path: ICON_TS, colorClass: 'text-feature-blue' }
  }
  if (ext === 'js' || ext === 'jsx' || ext === 'mjs' || ext === 'cjs') {
    return { path: ICON_JS, colorClass: 'text-project-yellow' }
  }
  if (ext === 'vue') {
    return { path: ICON_VUE, colorClass: 'text-feature-green' }
  }
  if (ext === 'rs') return { path: ICON_RUST, colorClass: 'text-project-orange' }
  if (ext === 'py') return { path: ICON_PYTHON, colorClass: 'text-project-blue' }
  if (ext === 'sh' || ext === 'bash' || ext === 'ps1' || ext === 'bat' || ext === 'cmd') {
    return { path: ICON_SHELL, colorClass: 'text-project-emerald' }
  }
  if (ext === 'go' || ext === 'java' || ext === 'kt' || ext === 'cs' || ext === 'c' || ext === 'cpp') {
    return { path: ICON_CODE, colorClass: 'text-feature-purple' }
  }
  if (ext === 'json') return { path: ICON_BRACES, colorClass: 'text-project-amber' }
  if (ext === 'yaml' || ext === 'yml' || ext === 'toml') return { path: ICON_CONFIG, colorClass: 'text-project-purple' }
  if (ext === 'md' || ext === 'mdx') return { path: ICON_MARKDOWN, colorClass: 'text-project-cyan' }
  if (ext === 'txt' || ext === 'log') {
    return { path: ICON_DOC, colorClass: 'text-project-slate' }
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
  ghost.style.borderRadius = 'var(--radius-md)'
  ghost.style.border = '1px solid var(--color-ink-pen)'
  ghost.style.background = 'var(--color-surface)'
  ghost.style.color = 'var(--color-ink)'
  ghost.style.boxShadow = 'var(--shadow-bar)'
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
