import { computed, type Ref } from 'vue'
import { findAgentMentions } from '../agentMentions'
import { composerHighlightSegments, findAttachmentMentions, findTaskMentions } from '../composerMentions'
import { findMessageRefs } from '../messageRef'
import { useMessageLookup } from '../useMessageLookup'
import { useRoster } from '../useRoster'
import { useBacklog } from '../../backlog/useBacklog'
import type { ComposerAttachments } from './composerTypes'

// Só o destaque visual: o destino do pedido continua vindo das menções confirmadas.
export function useHighlightSegments(draft: Ref<string>, attachments: ComposerAttachments) {
  const roster = useRoster()
  const backlog = useBacklog()
  const findMessage = useMessageLookup()
  return computed(() =>
    composerHighlightSegments(draft.value, {
      agents: findAgentMentions(draft.value, roster.agents).map(({ start, end, agent }) => ({ start, end, agent: agent.id })),
      tasks: findTaskMentions(draft.value, backlog.items),
      attachments: findAttachmentMentions(draft.value, attachments.attachments.value),
      messages: findMessageRefs(draft.value, findMessage),
    }),
  )
}
