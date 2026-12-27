import { computed } from 'vue'
import { useBacklog } from '../../backlog/useBacklog'
import { useChannels } from '../../channels/useChannels'
import type { TurnActivity } from '../events'
import {
  filterPendingAgentsForScreen,
  formatPendingStatusLabel,
  groupPendingAgentsByState,
  type PendingAgentEntry,
} from '../pendingAgents'
import type { AgentProfile } from '../teamApi'
import { useFeed } from '../useFeed'
import type { ActiveThread } from './useActiveThread'

export interface PendingRun {
  entry: PendingAgentEntry
  activity: TurnActivity | undefined
}

// Agentes trabalhando na conversa aberta, um bloco por agente: os com atividade ao vivo primeiro.
export function usePendingActivity(active: ActiveThread) {
  const feed = useFeed()
  const channels = useChannels()
  const backlog = useBacklog()

  const agents = computed<AgentProfile[]>(() => {
    const screen = feed.screen
    return filterPendingAgentsForScreen(feed.pendingAgents, screen, {
      channels: channels.allChannels,
      thread: active.thread.value,
      agentItems: feed.stateItem,
      agentChannels: feed.stateChannel,
      triagingIds: backlog.triagingIds,
    })
  })

  const groups = computed(() => groupPendingAgentsByState(agents.value, feed.states, feed.stateSince))
  const runs = computed<PendingRun[]>(() =>
    groups.value
      .flatMap((group) => group.entries)
      .map((entry) => ({ entry, activity: feed.liveActivityOf(entry.agent.id, active.itemId.value) }))
      .sort((a, b) => Number(a.activity === undefined) - Number(b.activity === undefined)),
  )
  const statusLabel = computed(() => formatPendingStatusLabel(groups.value))

  return { agents, runs, statusLabel }
}

export type PendingActivity = ReturnType<typeof usePendingActivity>
