import { computed, nextTick } from 'vue'
import { useI18n } from 'vue-i18n'
import { mentionSpans, MENTION_TRIGGER } from '../composerMentions'
import type { Agent } from '../events'
import { useRequests } from '../useRequests'
import { useRoster } from '../useRoster'
import type { AgentProfile } from '../teamApi'
import type { ComposerDraft } from './composerTypes'

interface RecipientInput extends ComposerDraft {
  insertAtCaret: (agent: AgentProfile) => void
}

// O destinatário é a primeira menção confirmada; escolher outro troca essa menção em vez de somar uma nova.
export function useComposerRecipient({ draft, confirmed, placeCaret, insertAtCaret }: RecipientInput) {
  const { t } = useI18n()
  const roster = useRoster()
  const requests = useRequests()
  const spans = computed(() => mentionSpans(draft.value, confirmed.value))
  const selected = computed<Agent | null>(() => spans.value[0]?.agent ?? null)

  const queuedCounts = computed<Record<string, number>>(() => {
    const counts: Record<string, number> = {}
    for (const entry of requests.queue) counts[entry.to] = (counts[entry.to] ?? 0) + 1
    return counts
  })

  const tooltip = computed(() =>
    selected.value
      ? t('team.composer.recipientChange', { name: roster.nameOf(selected.value) })
      : t('team.composer.recipientChoose'),
  )

  function queueCountLabel(count: number): string {
    return t('team.composer.inQueue', { count })
  }

  function select(agentId: Agent): void {
    const target = roster.agents.find((agent) => agent.id === agentId)
    if (target === undefined) return
    const first = spans.value[0]
    if (first === undefined) {
      insertAtCaret(target)
      return
    }
    const replacement = `${MENTION_TRIGGER}${target.name}`
    const nextText = `${draft.value.slice(0, first.start)}${replacement}${draft.value.slice(first.end)}`
    const nextConfirmed = new Set(confirmed.value)
    nextConfirmed.delete(first.agent)
    nextConfirmed.add(target.id)
    draft.value = nextText
    confirmed.value = nextConfirmed
    const end = first.start + replacement.length
    void placeCaret(nextText.slice(end).startsWith(' ') ? end + 1 : end)
  }

  function pick(agentId: Agent | null): void {
    if (agentId) void nextTick(() => select(agentId))
  }

  return { spans, selected, queuedCounts, tooltip, queueCountLabel, select, pick }
}
