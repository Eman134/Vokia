import type { VoiceCallNote } from '../team/message/voiceCallBlock'
import type { ComposerTranslation } from 'vue-i18n'
import { t as globalT } from '../../i18n'
import type { Agent } from '../team/events'
import type { HtmlElementSelection } from './prototypeHtmlBridge'
import type { PrototypeBarTarget } from './usePrototypeEditor'

export interface AgentRequestTarget {
  agentName: string
  documentId: string
  documentTitle: string
  elements: readonly HtmlElementSelection[]
  prompt: string
}

function artifactLink(documentId: string, title: string): string {
  return `[${title}](artifact://${documentId})`
}

const MAX_SNIPPET_CHARS = 140
const INTERNAL_CLASS_RE = /\b__vokia_[\w-]*\b/g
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
  const sanitizedHtml = rawHtml
    .replace(INTERNAL_CLASS_RE, '')
    .replace(/\s+class="\s*"/g, '')
    .replace(/\s+/g, ' ')
    .trim()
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

function describeElement(element: HtmlElementSelection): string {
  const text = element.text ? ` "${element.text}"` : ''
  const meta = extractElementMeta(element)
  const extras: string[] = []
  if (meta.component) extras.push(`componente=${meta.component}`)
  if (meta.file) extras.push(`arquivo=${meta.file}`)
  if (meta.hints.length > 0) extras.push(meta.hints.join(' '))
  const suffix = extras.length > 0 ? ` [${extras.join(', ')}]` : ''
  const snippet = meta.snippet ? ` — \`${meta.snippet}\`` : ''
  return `\`${element.frameId}\` › \`${element.path || element.selector}\` <${element.tag}>${text}${suffix}${snippet}`
}

// Mensagem que vai para o compositor: aponta o artefato, os frames e os elementos. Como editar fica no prompt do agente, não na conversa.
export function agentRequestMessage(t: ComposerTranslation, target: AgentRequestTarget): string {
  const link = artifactLink(target.documentId, target.documentTitle)
  if (target.elements.length > 0) {
    const targets = target.elements.map(describeElement).join('; ')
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
): PrototypeBarRoute | null {
  const to = mention ?? target?.assignee ?? null
  if (!target || !to) return null
  const link = artifactLink(target.documentId, target.title)
  if (elements.length > 0) {
    const targets = elements.map(describeElement).join('; ')
    return { to, body: globalT('prototype.request.barSelection', { link, targets, prompt: body }) }
  }
  return { to, body: globalT('prototype.request.bar', { link, prompt: body }) }
}

// O que o agente precisa saber além da fala; a conversa mostra recolhido.
export function prototypeCallNotes(
  target: { documentId: string; title: string; elements?: readonly HtmlElementSelection[] },
  intent: 'direct' | 'balanced' | 'careful',
): VoiceCallNote[] {
  const note = (key: string, value: string): VoiceCallNote => ({ label: globalT(`prototype.request.callNotes.${key}`), value })
  const elements = target.elements ?? []
  const selection =
    elements.length > 0
      ? [note('selection', globalT('prototype.request.callSelection', { targets: elements.map(describeElement).join('; ') }))]
      : []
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
