import { computed, type Ref } from 'vue'
import { findAgentMentions } from '../agentMentions'
import { findArtifactTokens } from '../artifactToken'
import { composerHighlightSegments, findAttachmentMentions, findFileMentions, findTaskMentions } from '../composerMentions'
import { useRoster } from '../useRoster'
import { useBacklog } from '../../backlog/useBacklog'
import type { ComposerAttachments } from './composerTypes'

// Só o destaque visual: o destino do pedido continua vindo das menções confirmadas.
export function useHighlightSegments(draft: Ref<string>, attachments: ComposerAttachments) {
  const roster = useRoster()
  const backlog = useBacklog()
  return computed(() =>
    composerHighlightSegments(
      draft.value,
      findAgentMentions(draft.value, roster.agents).map(({ start, end, agent }) => ({ start, end, agent: agent.id })),
      findTaskMentions(draft.value, backlog.items),
      findAttachmentMentions(draft.value, attachments.attachments.value),
      findFileMentions(draft.value),
      findArtifactTokens(draft.value),
    ),
  )
}
