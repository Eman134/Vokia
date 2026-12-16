import { computed } from 'vue'
import { useDecisions } from '../../decisions/useDecisions'
import { useLearningSuggestions } from '../../memory/useLearningSuggestions'
import { useProjects } from '../../projects/useProjects'
import { isOriginInScreen } from '../pendingAgents'
import type { ConversationScreen } from '../timeline'
import { useFeed } from '../useFeed'
import type { ActiveThread } from './useActiveThread'
import type { ThreadRunCards } from './useThreadRunCards'

const CONSENT_KIND = 'consentimento'
const PLAN_ITEM_PREFIX = 'plano-'

interface ScopedCard {
  kind: string
  itemId: string | null
  channelId: number | null
  agent: string
}

// Pedidos que esperam o usuário na conversa aberta: permissão, decisão, consentimento e sugestão de memória.
export function useScreenInbox(active: ActiveThread, runCards: ThreadRunCards) {
  const feed = useFeed()
  const decisions = useDecisions()
  const learning = useLearningSuggestions()
  const projects = useProjects()

  // Na thread, a decisão do card (ou de um item do plano dele) some enquanto o card vivo já a mostra.
  function belongsToThread(itemId: string): boolean {
    const rootId = active.rootId.value
    if (feed.screen.kind !== 'thread' || !rootId || runCards.live.value) return false
    return itemId === rootId || itemId.startsWith(`${PLAN_ITEM_PREFIX}${rootId}.`)
  }

  function matchesScreen(card: ScopedCard): boolean {
    const screen = feed.screen
    if (screen.kind === 'logs') return false
    if (card.kind === CONSENT_KIND) return true
    if (card.itemId !== null) return belongsToThread(card.itemId)
    if (card.channelId !== null) return screen.kind === 'channel' && screen.channel === card.channelId
    if (screen.kind === 'agent') return card.agent === screen.agent
    if (screen.kind === 'copy') return card.agent === screen.baseAgent
    return false
  }

  // Consentimento para serviço externo também aparece no fio da conversa, onde o agente pediu.
  const consents = computed(() => decisions.cards.filter((card) => card.kind === CONSENT_KIND))
  const decisionCards = computed(() => decisions.cards.filter((card) => card.kind !== CONSENT_KIND && matchesScreen(card)))
  const resolvedDecisions = computed(() => decisions.resolved.filter((entry) => entry.card && matchesScreen(entry.card)))
  const permissions = computed(() => feed.permissions.filter((permission) => isOriginInScreen(permission.channelId, feed.screen)))

  const memorySuggestions = computed(() => {
    const screen = feed.screen
    if (screen.kind === 'logs' || projects.selected === null) return []
    return learning.pendingSuggestions.filter(
      (item) => !learning.snoozedIds.has(item.id) && suggestionFits(item, screen),
    )
  })

  const hasCards = computed(
    () =>
      feed.screen.kind !== 'logs' &&
      (permissions.value.length > 0 || consents.value.length > 0 || resolvedDecisions.value.length > 0 || decisionCards.value.length > 0 || memorySuggestions.value.length > 0),
  )

  return { consents, decisionCards, resolvedDecisions, permissions, memorySuggestions, hasCards }
}

function suggestionFits(item: { sourceAgent?: string | null; sourceCardId?: string | null }, screen: ConversationScreen): boolean {
  if (screen.kind === 'agent') return !item.sourceAgent || item.sourceAgent === screen.agent
  if (screen.kind === 'copy') return !item.sourceAgent || item.sourceAgent === screen.baseAgent
  if (screen.kind === 'thread') return !item.sourceCardId || item.sourceCardId === (screen.subItemId ?? screen.itemId)
  return true
}

export type ScreenInbox = ReturnType<typeof useScreenInbox>
