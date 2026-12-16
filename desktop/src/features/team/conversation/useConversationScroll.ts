import { computed, nextTick, onMounted, ref, watch } from 'vue'
import { useFollowEnd } from '../../../ui/useFollowEnd'
import { useFeed } from '../useFeed'
import { useVirtualTimeline } from '../useVirtualTimeline'

// Rolagem do fio: segue o fim enquanto o usuário está nele, virtualiza a lista e puxa o histórico antigo no topo.
export function useConversationScroll() {
  const feed = useFeed()
  const scroller = ref<HTMLElement | null>(null)
  const list = ref<HTMLElement | null>(null)
  const { followingEnd, onScroll: onFollowScroll, followEnd, jumpToEnd } = useFollowEnd(scroller)
  const items = computed(() => feed.timeline)
  const virtual = useVirtualTimeline(items, scroller, list, followingEnd, { onNearTop: autoLoadOlder })

  function autoLoadOlder(): void {
    if (!followingEnd.value && feed.screen.kind !== 'logs') void loadOlder()
  }

  // Ao inserir o histórico acima, mantém na tela o que o usuário estava lendo.
  async function loadOlder(): Promise<void> {
    if (feed.currentHistoryLoading || !feed.currentHistoryHasMore) return
    const element = scroller.value
    const previousHeight = element?.scrollHeight ?? 0
    const wasFollowing = followingEnd.value
    await feed.loadOlderHistory()
    await nextTick()
    if (element && !wasFollowing) element.scrollTop += element.scrollHeight - previousHeight
    virtual.syncScrollPosition()
  }

  function onScroll(): void {
    onFollowScroll()
    virtual.onScroll()
  }

  // Conversa recém-aberta começa no fim, como se o usuário já estivesse lá.
  watch(
    () => feed.screen,
    () => {
      followingEnd.value = true
      void followEnd()
    },
  )
  onMounted(followEnd)

  return { scroller, list, followingEnd, followEnd, jumpToEnd, virtual, loadOlder, onScroll }
}

export type ConversationScroll = ReturnType<typeof useConversationScroll>
