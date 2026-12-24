import { computed } from 'vue'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../../channels/channelRouting'
import { belongsToThread } from '../../decisions/decisionThread'
import { useDecisions } from '../../decisions/useDecisions'
import { useLearningSuggestions } from '../../memory/useLearningSuggestions'
import { useProjects } from '../../projects/useProjects'
import type { ConversationScreen } from '../timeline'
import { useFeed } from '../useFeed'
import type { ActiveThread } from './useActiveThread'
import type { ThreadRunCards } from './useThreadRunCards'

const CONSENT_KIND = 'consentimento'
const PERMISSION_KIND = 'permissao'

export interface ScopedCard {
  kind: string
  itemId: string | null
  channelId: number | null
  agent: string
  roomId?: string | null
}

// Na thread, a decisão do card (ou de um item do plano dele) some enquanto o card vivo já a mostra.
export function decisionMatchesScreen(
  card: ScopedCard,
  screen: ConversationScreen,
  activeRootId: string | null | undefined,
  hasLiveRunCard: boolean,
): boolean {
  // Thread avulsa mostra o próprio cartão; nenhum canal nem thread de card o repete.
  if (screen.kind === 'logs' || card.roomId) return false
  if (card.itemId !== null) {
    if (screen.kind !== 'thread' || !activeRootId || hasLiveRunCard) return false
    return belongsToThread(card.itemId, activeRootId)
  }
  if (screen.kind === 'all') return true
  if (screen.kind !== 'channel') return false
  const screenChannelId = screen.channel === GENERAL_CHANNEL_NAME ? GENERAL_CHANNEL_ID : screen.channel
  return screenChannelId === (card.channelId ?? GENERAL_CHANNEL_ID)
}

export function permissionMatchesScreen(
  permission: { agent: string; itemId?: string; channelId?: number; roomId?: string },
  screen: ConversationScreen,
  hasLiveRunCard: boolean,
): boolean {
  const card = { kind: PERMISSION_KIND, itemId: permission.itemId ?? null, channelId: permission.channelId ?? null, agent: permission.agent, roomId: permission.roomId }
  return decisionMatchesScreen(card, screen, screen.kind === 'thread' ? screen.itemId : null, hasLiveRunCard)
}

// Pedidos que esperam o usuário na conversa aberta: permissão, decisão, consentimento e sugestão de memória.
export function useScreenInbox(active: ActiveThread, runCards: ThreadRunCards) {
  const feed = useFeed()
  const decisions = useDecisions()
  const learning = useLearningSuggestions()
  const projects = useProjects()

  function matchesScreen(card: ScopedCard): boolean {
    return decisionMatchesScreen(card, feed.screen, active.rootId.value, Boolean(runCards.live.value))
  }

  // Consentimento é desenhado pela linha do tempo, com o mesmo escopo de qualquer mensagem.
  const decisionCards = computed(() => decisions.cards.filter((card) => card.kind !== CONSENT_KIND && matchesScreen(card)))
  const resolvedDecisions = computed(() =>
    decisions.resolved.filter(
      (entry) =>
        entry.card &&
        (entry.card.projectId === null || entry.card.projectId === projects.selected?.id) &&
        matchesScreen(entry.card),
    ),
  )
  const permissions = computed(() =>
    feed.projectPermissions.filter((permission) => permissionMatchesScreen(permission, feed.screen, Boolean(runCards.live.value))),
  )

  const memorySuggestions = computed(() => {
    const screen = feed.screen
    if (screen.kind === 'logs' || projects.selected === null) return []
    return learning.pendingSuggestions.filter(
      (item) => item.operation !== 'forget' && !learning.snoozedIds.has(item.id) && suggestionFits(item, screen),
    )
  })

  // Limpeza vale para o projeto inteiro, sem canal de origem: aparece só na visão geral.
  const cleanupSuggestions = computed(() =>
    feed.screen.kind === 'all' && projects.selected !== null
      ? learning.pendingSuggestions.filter((item) => item.operation === 'forget' && !learning.snoozedIds.has(item.id))
      : [],
  )

  const hasCards = computed(
    () =>
      feed.screen.kind !== 'logs' &&
      (permissions.value.length > 0 || memorySuggestions.value.length > 0 || cleanupSuggestions.value.length > 0),
  )

  return { decisionCards, resolvedDecisions, permissions, memorySuggestions, cleanupSuggestions, hasCards }
}

function suggestionFits(item: { sourceCardId?: string | null }, screen: ConversationScreen): boolean {
  if (screen.kind === 'thread') {
    return Boolean(item.sourceCardId) && item.sourceCardId === (screen.subItemId ?? screen.itemId)
  }
  if (screen.kind === 'channel') {
    return !item.sourceCardId
  }
  return screen.kind === 'all'
}

export type ScreenInbox = ReturnType<typeof useScreenInbox>
