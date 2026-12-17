import type { ComposerTranslation } from 'vue-i18n'
import type { HtmlElementSelection } from './prototypeHtmlBridge'

export interface AgentRequestTarget {
  agentName: string
  documentId: string
  documentTitle: string
  frameId: string | null
  element: HtmlElementSelection | null
  prompt: string
}

// Mensagem que vai para o compositor: aponta o artefato, o frame e o elemento, e orienta o agente a editar por patch.
export function agentRequestMessage(t: ComposerTranslation, target: AgentRequestTarget): string {
  const link = `[${target.documentTitle}](artifact://${target.documentId})`
  const element = target.element
  if (target.frameId && element) {
    const text = element.text ? ` "${element.text}"` : ''
    return t('prototype.request.element', {
      agent: target.agentName,
      link,
      frame: target.frameId,
      selector: element.path || element.selector,
      tag: element.tag,
      text,
      prompt: target.prompt,
    })
  }
  return t('prototype.request.canvas', { agent: target.agentName, link, prompt: target.prompt })
}
