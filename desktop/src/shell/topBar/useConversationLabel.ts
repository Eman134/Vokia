import { computed, type Ref } from 'vue'
import { useI18n } from 'vue-i18n'
import { GENERAL_CHANNEL_NAME, LOGS_CHANNEL_NAME } from '../../features/channels/channelRouting'
import { useChannels } from '../../features/channels/useChannels'
import { agentName } from '../../features/team/agents'
import { splitThreads } from '../../features/team/threadStatus'
import { useFeed } from '../../features/team/useFeed'
import { useThreads } from '../../features/team/useThreads'
import { useNavigation } from '../useNavigation'

const SHORT_THREAD_ID_MAX = 12

interface ThreadRef {
  itemId: string
  publicId?: string
  title: string
}

// Ids longos (ex.: uuid) não ajudam a reconhecer o fio; nesse caso só o título aparece.
export function shortThreadId(thread: Pick<ThreadRef, 'itemId' | 'publicId'>): string | null {
  const raw = (thread.publicId ?? thread.itemId).trim()
  return raw.length > 0 && raw.length <= SHORT_THREAD_ID_MAX ? raw : null
}

function threadLabel(thread: ThreadRef): string {
  const id = shortThreadId(thread)
  return id ? `${id} · ${thread.title}` : thread.title
}

// Rótulo da conversa aberta no breadcrumb e a lista de fios, ativos primeiro e mais recentes antes.
export function useConversationLabel(terminalsActive: Ref<boolean>) {
  const { t } = useI18n()
  const feed = useFeed()
  const channels = useChannels()
  const threads = useThreads()
  const navigation = useNavigation()

  const orderedThreads = computed(() => {
    const { active, done } = splitThreads(threads.threads)
    const byRecent = (a: { lastActivity: number }, b: { lastActivity: number }) => b.lastActivity - a.lastActivity
    return [...active.sort(byRecent), ...done.sort(byRecent)]
  })

  function threadScreenLabel(itemId: string, subItemId?: string): string {
    const thread = threads.find(itemId)
    if (!subItemId) return thread ? threadLabel(thread) : itemId
    const sub = thread?.subthreads.find((candidate) => candidate.itemId === subItemId)
    return sub ? threadLabel(sub) : subItemId
  }

  const label = computed(() => {
    if (terminalsActive.value || navigation.page !== 'conversas') return null
    const screen = feed.screen
    switch (screen.kind) {
      case 'channel': {
        if (screen.channel === GENERAL_CHANNEL_NAME) return `#${GENERAL_CHANNEL_NAME}`
        const found = channels.findById(screen.channel)
        return found ? `#${found.name}` : null
      }
      case 'triage':
        return t('nav.backlog')
      case 'logs':
        return LOGS_CHANNEL_NAME
      case 'agent':
        return `@${agentName(screen.agent)}`
      case 'copy':
        return `@${agentName(screen.baseAgent)}`
      case 'thread':
        return threadScreenLabel(screen.itemId, screen.subItemId)
      default:
        return null
    }
  })

  return { label, orderedThreads }
}
