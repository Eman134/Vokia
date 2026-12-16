import { computed, type Ref } from 'vue'
import { protocolMessageRow } from '../activitySummary'
import type { VokiaMessage } from '../events'
import { useBacklog } from '../../backlog/useBacklog'

export const PLAN_READY_ROW_ID = 'protocol-plan-ready'
const SHORT_CARD_ID = /^(\d{2,4})-/

// "Plano pronto" mostra o título do card quando ele já está no backlog.
export function useProtocolRow(message: Ref<VokiaMessage>) {
  const backlog = useBacklog()
  return computed(() => {
    const { text, itemId } = message.value
    const row = protocolMessageRow(text)
    if (row?.id !== PLAN_READY_ROW_ID || !itemId || !row.chip) return row
    const cardTitle = backlog.items.find((candidate) => candidate.id === itemId)?.title?.trim()
    const shortId = itemId.match(SHORT_CARD_ID)?.[1] ?? itemId
    const label = !cardTitle
      ? `${shortId} · ${row.chip.label}`
      : cardTitle.startsWith(shortId)
        ? cardTitle
        : `${shortId} · ${cardTitle}`
    return { ...row, chip: { ...row.chip, label, title: '' } }
  })
}
