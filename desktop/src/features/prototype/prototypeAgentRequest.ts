import { prototypeRequestBlock } from '../team/message/prototypeRequestBlock'
import type { VoiceCallNote } from '../team/message/voiceCallBlock'
import type { ComposerTranslation } from 'vue-i18n'
import { t as globalT } from '../../i18n'
import type { Agent } from '../team/events'
import { withoutEditorMarks } from './prototypeElementSource'
import type { AreaRect, CoveredElement, HtmlElementSelection, PrototypeArea, PrototypeAreaFrame } from './prototypeHtmlBridge'
import { STAGE_PADDING } from './prototypeLayout'
import type { PrototypeBarTarget } from './usePrototypeEditor'

export interface AgentRequestTarget {
  agentName: string
  documentId: string
  documentTitle: string
  elements: readonly HtmlElementSelection[]
  area?: PrototypeArea | null
  prompt: string
}

function artifactLink(documentId: string, title: string): string {
  return `[${title}](artifact://${documentId})`
}

const MAX_SNIPPET_CHARS = 140
// Acima disso o elemento conta como inteiro na área.
const WHOLE_SHARE = 0.95
const PAGE_TAGS = ['body', 'html']
const ATTR_COMPONENT_RE = /\bdata-(?:v-)?component="([^"]+)"/i
const ATTR_FILE_RE = /\bdata-(?:file|source)="([^"]+)"/i
const ATTR_TESTID_RE = /\bdata-testid="([^"]+)"/i
const ATTR_ARIA_RE = /\baria-label="([^"]+)"/i
const ATTR_CLASS_RE = /\bclass="([^"]+)"/i

function extractElementMeta(element: HtmlElementSelection): {
  component: string | null
  file: string | null
  hints: string[]
  snippet: string | null
} {
  const rawHtml = element.outerHtml ?? ''
  const sanitizedHtml = withoutEditorMarks(rawHtml).replace(/\s+/g, ' ').trim()
  const component = ATTR_COMPONENT_RE.exec(sanitizedHtml)?.[1]?.trim() || null
  const file = ATTR_FILE_RE.exec(sanitizedHtml)?.[1]?.trim() || null
  const hints: string[] = []
  const testId = ATTR_TESTID_RE.exec(sanitizedHtml)?.[1]?.trim()
  const ariaLabel = ATTR_ARIA_RE.exec(sanitizedHtml)?.[1]?.trim()
  const classes = (ATTR_CLASS_RE.exec(sanitizedHtml)?.[1] ?? '')
    .split(/\s+/)
    .map((c) => c.trim())
    .filter((c) => c && !c.startsWith('__vokia_'))
    .slice(0, 3)
  if (classes.length > 0) hints.push(`.${classes.join('.')}`)
  if (testId) hints.push(`testid=${testId}`)
  if (ariaLabel) hints.push(`aria="${ariaLabel}"`)
  const snippet = sanitizedHtml
    ? sanitizedHtml.length > MAX_SNIPPET_CHARS
      ? `${sanitizedHtml.slice(0, MAX_SNIPPET_CHARS)}…`
      : sanitizedHtml
    : null
  return { component, file, hints, snippet }
}

// O trecho vai literal: é ele que o agente usa de âncora no patch.
function verbatim(html: string): string {
  if (html.includes('\n')) return `\n\`\`\`html\n${html}\n\`\`\``
  return html.includes('`') ? `\`\` ${html} \`\`` : `\`${html}\``
}

function describeSnippet(element: HtmlElementSelection, approximate: string | null): string[] {
  const { source } = element
  if (source?.find) {
    const key = source.occurrences > 1 ? 'findRepeated' : 'find'
    return [globalT(`prototype.request.target.${key}`, { html: verbatim(source.find), count: source.occurrences })]
  }
  return approximate ? [globalT('prototype.request.target.approximate', { html: verbatim(approximate) })] : []
}

function describeElement(element: HtmlElementSelection): string {
  const text = element.text ? ` "${element.text}"` : ''
  const meta = extractElementMeta(element)
  const { source } = element
  const component = meta.component ?? source?.component
  const extras = [
    ...(component ? [globalT('prototype.request.target.component', { name: component })] : []),
    ...(meta.file ? [globalT('prototype.request.target.file', { name: meta.file })] : []),
    ...(source?.find || meta.hints.length === 0 ? [] : [meta.hints.join(' ')]),
  ]
  const suffix = extras.length > 0 ? ` [${extras.join(', ')}]` : ''
  const screen = source ? ` (${globalT('prototype.request.target.screen', { title: source.frameTitle, revision: source.revision })})` : ''
  const lines = [`\`${element.frameId}\`${screen} › \`${element.path || element.selector}\` <${element.tag}>${text}${suffix}`, ...describeSnippet(element, meta.snippet)]
  if (source && source.similar.length > 0) {
    const frames = source.similar.map(({ frameId, count }) => `\`${frameId}\` (${count})`).join(', ')
    lines.push(globalT('prototype.request.target.similar', { frames }))
  }
  return lines.join('\n')
}

function describeCovered(element: CoveredElement): string {
  const part = element.share < WHOLE_SHARE ? globalT('prototype.request.target.areaPart', { percent: Math.max(1, Math.round(element.share * 100)) }) : ''
  return `- ${part}${describeElement(element)}`
}

function sideOf(element: AreaRect, area: AreaRect): 'above' | 'below' | 'left' | 'right' {
  const gaps = {
    above: area.top - (element.top + element.height),
    below: element.top - (area.top + area.height),
    left: area.left - (element.left + element.width),
    right: element.left - (area.left + area.width),
  }
  return (Object.keys(gaps) as (keyof typeof gaps)[]).reduce((best, side) => (gaps[side] > gaps[best] ? side : best))
}

function describeNear(element: HtmlElementSelection, area: AreaRect): string {
  const text = element.text ? ` "${element.text}"` : ''
  return `\`${element.path}\`${text} (${globalT(`prototype.request.target.side.${sideOf(element.rect, area)}`)})`
}

function describeContainer(container: HtmlElementSelection, area: AreaRect): string {
  const offset = { x: Math.round(area.left - container.rect.left), y: Math.round(area.top - container.rect.top) }
  const inside = globalT('prototype.request.target.areaInside', { path: `\`${container.path}\``, ...offset })
  return [inside, ...describeSnippet(container, null)].join(' ')
}

// A área é o alvo; o que há nela e em volta vai só para o agente achar o ponto no código.
function describeAreaFrame({ frameId, rect, scroll, covered, container, near }: PrototypeAreaFrame): string {
  const measures = { x: Math.round(rect.left + scroll.x), y: Math.round(rect.top + scroll.y), width: Math.round(rect.width), height: Math.round(rect.height) }
  const lines = [globalT('prototype.request.target.area', { frame: `\`${frameId}\``, ...measures })]
  if (container && !PAGE_TAGS.includes(container.tag)) lines.push(describeContainer(container, rect))
  if (covered.length > 0) lines.push(globalT('prototype.request.target.areaCovers'), ...covered.map(describeCovered))
  else if (near.length > 0) lines.push(globalT('prototype.request.target.areaNear', { elements: near.map((element) => describeNear(element, rect)).join('; ') }))
  return lines.join('\n')
}

function describeArea(area: PrototypeArea): string[] {
  if (area.frames.length === 0) {
    const { x, y, width, height } = area.stage
    return [
      globalT('prototype.request.target.freeArea', {
        x: Math.round(x - STAGE_PADDING),
        y: Math.round(y - STAGE_PADDING),
        width: Math.round(width),
        height: Math.round(height),
      }),
    ]
  }
  const more = area.more > 0 ? [globalT('prototype.request.target.more', { count: area.more })] : []
  return [...area.frames.map(describeAreaFrame), ...more]
}

// Vazio quando nada está selecionado: o pedido vale para o protótipo inteiro.
function describeTargets(elements: readonly HtmlElementSelection[], area: PrototypeArea | null | undefined): string {
  return [...(area ? describeArea(area) : []), ...elements.map(describeElement)].join('\n\n')
}

// Mensagem que vai para o compositor: aponta o artefato, os frames e os elementos. Como editar fica no prompt do agente, não na conversa.
export function agentRequestMessage(t: ComposerTranslation, target: AgentRequestTarget): string {
  const link = artifactLink(target.documentId, target.documentTitle)
  const targets = describeTargets(target.elements, target.area)
  if (targets) {
    return t('prototype.request.element', { agent: target.agentName, link, targets, prompt: target.prompt })
  }
  return t('prototype.request.canvas', { agent: target.agentName, link, prompt: target.prompt })
}

export interface PrototypeBarRoute {
  to: Agent
  body: string
}

// Na ActionBar o pedido vai a quem foi @mencionado ou, sem menção, ao agente do protótipo; o corpo leva o link e a seleção atual.
export function prototypeBarRoute(
  target: PrototypeBarTarget | null,
  mention: Agent | null,
  body: string,
  elements: readonly HtmlElementSelection[] = [],
  area: PrototypeArea | null = null,
): PrototypeBarRoute | null {
  const to = mention ?? target?.assignee ?? null
  if (!target || !to) return null
  const link = artifactLink(target.documentId, target.title)
  const targets = describeTargets(elements, area)
  if (targets) {
    return {
      to,
      body: globalT('prototype.request.barSelection', {
        link,
        targets: prototypeRequestBlock(target.documentId, target.title, targets),
        prompt: body,
      }),
    }
  }
  return { to, body: globalT('prototype.request.bar', { link, prompt: body }) }
}

// O que o agente precisa saber além da fala; a conversa mostra recolhido.
export function prototypeCallNotes(
  target: { documentId: string; title: string; elements?: readonly HtmlElementSelection[]; area?: PrototypeArea | null },
  intent: 'direct' | 'balanced' | 'careful',
): VoiceCallNote[] {
  const note = (key: string, value: string): VoiceCallNote => ({ label: globalT(`prototype.request.callNotes.${key}`), value })
  const targets = describeTargets(target.elements ?? [], target.area)
  const selection = targets ? [note('selection', globalT('prototype.request.callSelection', { targets }))] : []
  return [
    note('target', artifactLink(target.documentId, target.title)),
    ...selection,
    note('doubt', globalT(`prototype.request.callGuidance.${intent}`)),
    note('transcript', globalT('prototype.request.callTranscript')),
  ]
}

export function prototypeCardRequest(
  t: ComposerTranslation,
  target: { documentId: string; documentTitle: string; screen: string | null },
): { title: string; description: string } {
  const link = artifactLink(target.documentId, target.documentTitle)
  if (target.screen) {
    return {
      title: t('prototype.card.screenTitle', { screen: target.screen, prototype: target.documentTitle }),
      description: t('prototype.card.screenDescription', { screen: target.screen, link }),
    }
  }
  return {
    title: t('prototype.card.title', { prototype: target.documentTitle }),
    description: t('prototype.card.description', { link }),
  }
}
