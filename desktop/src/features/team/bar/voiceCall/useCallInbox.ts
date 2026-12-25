import { computed } from 'vue'
import { useNavigation } from '../../../../shell/useNavigation'
import { useBalloons } from '../../../balloon/useBalloons'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../../../channels/channelRouting'
import { acceptsTypedAnswer, optionMessage } from '../../../decisions/decisionCopy'
import { belongsToThread } from '../../../decisions/decisionThread'
import { useDecisions, type PanelCard } from '../../../decisions/useDecisions'
import { agentName } from '../../agents'
import { useFeed } from '../../useFeed'
import { useCallReplies } from './callReplies'
import { matchSpokenOption } from './spokenOption'
import { replyScopeOf } from './useCallLog'
import { useVoiceCallStore } from './useVoiceCallStore'

// O que a chamada tem a mostrar ao usuário: só itens da conversa dela; os de outras telas seguem pendentes lá.
export function useCallInbox() {
  const call = useVoiceCallStore()
  const decisions = useDecisions()
  const balloons = useBalloons()
  const feed = useFeed()
  const { repliesBetween } = useCallReplies()
  const navigation = useNavigation()

  function belongsToCall(card: Pick<PanelCard, 'agent' | 'itemId' | 'channelId' | 'roomId'>): boolean {
    const target = call.target
    if (!target) return false
    if (target.kind === 'room') return card.roomId === target.roomId
    if (target.itemId) return card.itemId !== null && belongsToThread(card.itemId, target.itemId)
    return card.itemId === null && card.channelId === target.channelId && card.agent === target.agent
  }

  const cards = computed(() => decisions.cards.filter(belongsToCall))
  const card = computed<PanelCard | null>(() => cards.value[0] ?? null)

  // Permissão, consentimento e aprovação exigem toque: a transcrição pode inventar um "sim".
  const acceptsVoice = computed(() => {
    const current = card.value
    if (current === null || current.decisionId === null) return false
    return current.questions.length > 0 || acceptsTypedAnswer(current.kind, current.options.length)
  })
  // O backend toma mensagem enviada à conversa como resposta da decisão aberta, aprovação inclusive.
  const holdsRequests = computed(() => card.value !== null && card.value.decisionId !== null)
  const askedAt = computed(() => {
    const id = card.value?.decisionId
    return acceptsVoice.value && id != null ? (decisions.createdAt[id] ?? 0) : null
  })

  const notice = computed(() => balloons.items.filter((item) => item.kind === 'error' || item.kind === 'limit').at(-1) ?? null)

  // Com a conversa da chamada aberta, a resposta já aparece nela: o cartão só a repetiria por cima.
  const conversationVisible = computed(() => {
    const target = call.target
    if (!target) return false
    if (target.kind === 'room') {
      return navigation.page === 'work-hub' && navigation.workView.kind === 'room' && navigation.workView.roomId === target.roomId
    }
    if (!navigation.conversationOpen) return false
    const screen = feed.screen
    if (target.itemId) return screen.kind === 'thread' && screen.itemId === target.itemId
    return screen.kind === 'channel' && (screen.channel === GENERAL_CHANNEL_NAME ? GENERAL_CHANNEL_ID : screen.channel) === target.channelId
  })

  const reply = computed(() => {
    const target = call.target
    if (!target || conversationVisible.value) return null
    return repliesBetween(replyScopeOf(target), call.repliesAfter).at(-1)?.text ?? null
  })

  function answer(text: string): void {
    const current = card.value
    if (current === null || current.decisionId === null) return
    if (current.questions.length > 0) {
      call.spokenAnswer = { text }
      return
    }
    const value = matchSpokenOption(current.options, text) ?? text
    if (current.kind !== 'permissao') {
      decisions.answer(current.decisionId, value, optionMessage(current.kind, agentName(current.agent), value))
    }
  }

  // Na chamada não há painel para desfazer: a resposta segue na hora em vez de esperar a janela de desfazer.
  const unsentIds = computed(() =>
    decisions.resolved.flatMap((entry) =>
      !entry.sent && entry.decisionId !== null && entry.card && belongsToCall(entry.card) ? [entry.decisionId] : [],
    ),
  )

  return { cards, card, acceptsVoice, holdsRequests, askedAt, notice, reply, answer, unsentIds }
}
