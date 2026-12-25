import { computed, type Ref } from 'vue'
import { splitVokiaConfirmations } from '../activitySummary'
import type { VokiaMessage } from '../events'
import { extractChannelInvites, extractInlineDecisions } from '../inlineDecision'
import { extractCallRecap } from './callRecapBlock'
import { extractEntityCards } from './entityCardBlock'
import { extractAttachments } from '../../attachments/attachmentBlock'
import { extractAgentVisualPreviews } from '../../attachments/visualPreviews'
import { extractConnectorCards } from '../../mcp/connectorCardBlock'
import { useProjects } from '../../projects/useProjects'

// Separa a resposta do agente em camadas: confirmações, anexos, conectores, decisões e convites.
export function useAgentContent(message: Ref<VokiaMessage>) {
  const projects = useProjects()
  const recap = computed(() => extractCallRecap(message.value.text))
  const confirmations = computed(() => splitVokiaConfirmations(recap.value.text))
  const content = computed(() => extractAttachments(confirmations.value.rest))
  const entities = computed(() => extractEntityCards(content.value.text))
  const connectors = computed(() => extractConnectorCards(entities.value.text))
  const decisions = computed(() => extractInlineDecisions(connectors.value.text))
  const invites = computed(() => extractChannelInvites(decisions.value.cleanText))
  const visualPreviews = computed(() =>
    extractAgentVisualPreviews(
      invites.value.cleanText,
      message.value.activity?.tools,
      projects.selected?.path,
      content.value.attachments,
    ),
  )

  return {
    confirmationRows: computed(() => confirmations.value.rows),
    cleanText: computed(() => invites.value.cleanText),
    attachments: computed(() => content.value.attachments),
    callRecap: computed(() => recap.value.recap),
    entityCards: computed(() => entities.value.cards),
    connectorCards: computed(() => connectors.value.cards),
    decisions: computed(() => decisions.value.decisions),
    invites: computed(() => invites.value.invites),
    visualPreviews,
  }
}
