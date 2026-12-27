import type { HtmlElementSelection, PrototypeArea } from './prototypeHtmlBridge'
import type { PrototypeDocument } from './prototypeTypes'

export const MAX_FIND_CHARS = 600
const INTERNAL_CLASS_RE = /\s*__vokia_[\w-]+/g
const EMPTY_CLASS_RE = /\s+class="\s*"/g
const OPENING_TAG_RE = /^<[a-z][^\s>]*(?:"[^"]*"|'[^']*'|[^'">])*>/i
const CLASS_RE = /\sclass="([^"]+)"/i
const COMPONENT_RE = /\bdata-(?:v-)?component="([^"]+)"/i

export interface ElementSource {
  frameTitle: string
  revision: number
  // Trecho que existe literalmente no HTML do frame e serve de `find` em prototype_patch_frame; null se não deu para achar.
  find: string | null
  occurrences: number
  component: string | null
  similar: { frameId: string; count: number }[]
}

// O DOM carrega as marcas do editor, que não existem no código-fonte.
export function withoutEditorMarks(outerHtml: string): string {
  return outerHtml.replace(INTERNAL_CLASS_RE, '').replace(EMPTY_CLASS_RE, '')
}

function countOf(html: string, piece: string): number {
  return html.split(piece).length - 1
}

// Do ponto do elemento, o menor começo que só aparece uma vez no frame.
function shortestUnique(html: string, element: string, openingTag: string): string {
  let size = openingTag.length
  while (size < MAX_FIND_CHARS && countOf(html, element.slice(0, size)) > 1) size += 1
  return element.slice(0, size)
}

function anchorIn(html: string, element: string): string | null {
  const openingTag = OPENING_TAG_RE.exec(element)?.[0] ?? ''
  if (html.includes(element)) return element.length <= MAX_FIND_CHARS ? element : shortestUnique(html, element, openingTag)
  return openingTag && html.includes(openingTag) ? openingTag : null
}

function escapeRegExp(text: string): string {
  return text.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
}

// Mesma tag com as mesmas classes é o mesmo componente visual, ainda que os outros atributos mudem.
function similarFrames(proto: PrototypeDocument, element: HtmlElementSelection, outerHtml: string): ElementSource['similar'] {
  const classes = CLASS_RE.exec(OPENING_TAG_RE.exec(outerHtml)?.[0] ?? '')?.[1]
  if (!classes) return []
  const pattern = new RegExp(`<${escapeRegExp(element.tag)}\\b[^>]*\\sclass="${escapeRegExp(classes)}"`, 'gi')
  return proto.frames
    .filter((frame) => frame.id !== element.frameId)
    .map((frame) => ({ frameId: frame.id, count: frame.html?.match(pattern)?.length ?? 0 }))
    .filter(({ count }) => count > 0)
}

function componentOf(proto: PrototypeDocument, outerHtml: string): string | null {
  const named = COMPONENT_RE.exec(outerHtml)?.[1]?.trim()
  if (named) return named
  const openingTag = OPENING_TAG_RE.exec(outerHtml)?.[0]
  if (!openingTag) return null
  return Object.entries(proto.components ?? {}).find(([, html]) => html.includes(openingTag))?.[0] ?? null
}

// Liga o elemento do DOM ao código-fonte do frame, para o agente ir direto ao trecho sem ler a tela inteira.
export function elementSource(proto: PrototypeDocument, element: HtmlElementSelection): ElementSource | undefined {
  const frame = proto.frames.find((item) => item.id === element.frameId)
  if (!frame) return undefined
  const outerHtml = Object.entries(proto.assets).reduce(
    (html, [name, data]) => html.split(data).join(`asset:${name}`),
    withoutEditorMarks(element.outerHtml),
  )
  const html = frame.html ?? ''
  const find = anchorIn(html, outerHtml)
  return {
    frameTitle: frame.title,
    revision: frame.revision,
    find,
    occurrences: find ? countOf(html, find) : 0,
    component: componentOf(proto, outerHtml),
    similar: similarFrames(proto, element, outerHtml),
  }
}

export function withSource<T extends HtmlElementSelection>(proto: PrototypeDocument, element: T): T {
  return { ...element, source: elementSource(proto, element) }
}

export function areaWithSources(proto: PrototypeDocument, area: PrototypeArea): PrototypeArea {
  const frames = area.frames.map((frame) => ({
    ...frame,
    covered: frame.covered.map((element) => withSource(proto, element)),
    container: frame.container && withSource(proto, frame.container),
  }))
  return { ...area, frames }
}
