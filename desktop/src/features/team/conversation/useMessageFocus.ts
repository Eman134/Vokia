import { nextTick, onBeforeUnmount, ref, watch } from 'vue'
import { useNavigation, type PendingMessageTarget } from '../../../shell/useNavigation'
import { GENERAL_CHANNEL_NAME } from '../../channels/channelRouting'
import { ALL_SCREEN, type ConversationScreen } from '../timeline'
import { useFeed } from '../useFeed'
import { messageKeyOf, timelineItemContainsKey } from './messageKeys'
import type { ConversationScroll } from './useConversationScroll'

const HIGHLIGHT_DURATION_MS = 2200

// Abre a conversa de uma mensagem pedida de fora (busca, inbox), rola até ela e a destaca por um instante.
export function useMessageFocus(scroll: ConversationScroll) {
  const feed = useFeed()
  const navigation = useNavigation()
  const highlightedKey = ref<string | null>(null)
  let highlightTimer: ReturnType<typeof setTimeout> | null = null

  function screenOf(target: PendingMessageTarget): ConversationScreen {
    if (target.itemId) return { kind: 'thread', itemId: target.itemId }
    return { kind: 'channel', channel: target.channelId ?? GENERAL_CHANNEL_NAME }
  }

  function isShowing(screen: ConversationScreen): boolean {
    const current = feed.screen
    if (screen.kind === 'thread') return current.kind === 'thread' && current.itemId === screen.itemId
    return screen.kind === 'channel' && current.kind === 'channel' && current.channel === screen.channel
  }

  function indexOf(key: string): number {
    return feed.timeline.findIndex((item) => timelineItemContainsKey(item, key))
  }

  // Mensagem filtrada para fora da tela escolhida cai em "todos", onde sempre aparece.
  async function scrollTo(key: string): Promise<void> {
    let index = indexOf(key)
    if (index === -1) {
      feed.showScreen(ALL_SCREEN)
      await nextTick()
      index = indexOf(key)
    }
    if (index !== -1) await scroll.virtual.scrollToIndex(index, 'center')
    scroll.scroller.value?.querySelector<HTMLElement>(`[data-message-key="${CSS.escape(key)}"]`)?.scrollIntoView({ behavior: 'smooth', block: 'center' })
  }

  function highlight(key: string): void {
    highlightedKey.value = key
    if (highlightTimer !== null) clearTimeout(highlightTimer)
    highlightTimer = setTimeout(() => {
      highlightedKey.value = null
      highlightTimer = null
    }, HIGHLIGHT_DURATION_MS)
  }

  function focus(target: PendingMessageTarget): boolean {
    const screen = screenOf(target)
    if (!isShowing(screen)) feed.showScreen(screen)
    const key = `${target.time}:${target.from}`
    if (!feed.feed.some((entry) => messageKeyOf(entry) === key)) return false
    void nextTick(() => scrollTo(key))
    highlight(key)
    return true
  }

  // O alvo pode chegar antes da mensagem: tenta de novo a cada mensagem nova até achá-la.
  watch(
    [() => navigation.pendingMessageTarget, () => feed.feed.length],
    () => {
      const target = navigation.pendingMessageTarget
      if (target && focus(target)) navigation.takePendingMessageTarget()
    },
    { immediate: true },
  )

  onBeforeUnmount(() => {
    if (highlightTimer !== null) clearTimeout(highlightTimer)
  })

  return { highlightedKey, scrollTo }
}
