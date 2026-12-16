import { computed, type Ref } from 'vue'
import { useBacklog } from '../../backlog/useBacklog'
import { useChannels } from '../../channels/useChannels'
import { useProjects } from '../../projects/useProjects'
import { useTaskCards } from '../taskCard/useTaskCards'
import {
  buildTimeline,
  executionExtras,
  partitionThread,
  screenEntries,
  type ConversationScreen,
  type ExecutionWindow,
  type FeedEntry,
  type ThreadPartition,
  type TimelineItem,
} from '../timeline'
import type { AgentStateMaps } from './useAgentStateMaps'

// A lista que a conversa desenha para a tela aberta, a partir do feed bruto.
export function useFeedTimeline(feed: Ref<FeedEntry[]>, screen: Ref<ConversationScreen>, maps: AgentStateMaps) {
  const projects = useProjects()
  const channels = useChannels()

  // Agentes ocupados nos cards da tela: a mensagem deles entra na thread mesmo sem citar o card.
  function screenAgents(target: ConversationScreen): { agents?: Set<string>; triagingIds?: ReadonlySet<string> } {
    if (target.kind === 'thread') return { agents: maps.activeAgentsForItems(new Set([target.subItemId ?? target.itemId])) }
    if (target.kind === 'triage') {
      const triagingIds = useBacklog().triagingIds
      return { agents: maps.activeAgentsForItems(triagingIds), triagingIds }
    }
    return {}
  }

  function entriesOf(target: ConversationScreen): readonly FeedEntry[] {
    const { agents, triagingIds } = screenAgents(target)
    return screenEntries(feed.value, target, channels.allChannels, agents, triagingIds)
  }

  // Na thread de um card, cada execução vira um card vivo: o andamento dela sai da conversa e vai para o card.
  // useTaskCards é lido aqui dentro, e não no setup, porque ele também depende do store do feed.
  const threadCards = computed(() => {
    const current = screen.value
    return current.kind === 'thread' ? useTaskCards().cardsOf(projects.selected?.id ?? null, current.itemId) : []
  })

  const threadPartition = computed<ThreadPartition | null>(() => {
    if (screen.value.kind !== 'thread') return null
    const windows: ExecutionWindow[] = threadCards.value.map((card) => card.execution)
    return partitionThread(entriesOf(screen.value), windows)
  })

  const timeline = computed<TimelineItem[]>(() => {
    const partition = threadPartition.value
    if (partition !== null) {
      const cards = threadCards.value
      const extras = executionExtras(
        cards.map((card) => card.execution),
        cards.flatMap((card) => card.artifacts),
      )
      return buildTimeline(partition.visible, false, extras)
    }
    return buildTimeline(entriesOf(screen.value), screen.value.kind === 'logs')
  })

  const absorbedByExecution = computed(() => threadPartition.value?.absorbed ?? new Map<number, FeedEntry[]>())

  return { timeline, absorbedByExecution, entriesOf }
}
