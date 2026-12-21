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

function describeElement(element: HtmlElementSelection): string {
  const text = element.text ? ` "${element.text}"` : ''
  return `\`${element.frameId}\` › \`${element.path || element.selector}\` <${element.tag}>${text}`
}

// Mensagem que vai para o compositor: aponta o artefato, os frames e os elementos, e orienta o agente a editar por patch.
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

// Na ActionBar o pedido vai a quem foi @mencionado ou, sem menção, ao agente do protótipo; o corpo leva o link e a orientação de patch.
export function prototypeBarRoute(target: PrototypeBarTarget | null, mention: Agent | null, body: string): PrototypeBarRoute | null {
  const to = mention ?? target?.assignee ?? null
  if (!target || !to) return null
  const link = artifactLink(target.documentId, target.title)
  return { to, body: globalT('prototype.request.bar', { link, prompt: body }) }
}

export function prototypeCallRequest(
  target: { documentId: string; title: string },
  intent: 'direct' | 'balanced' | 'careful',
  speech: string,
): string {
  const link = artifactLink(target.documentId, target.title)
  const guidance = globalT(`prototype.request.callGuidance.${intent}`)
  return globalT('prototype.request.call', { link, guidance, prompt: speech })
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
