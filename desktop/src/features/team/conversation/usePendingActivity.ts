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

export interface LiveRun {
  entry: PendingAgentEntry
  activity: TurnActivity
}

// Agentes trabalhando na conversa aberta: os com atividade ao vivo ganham bloco próprio; os demais, grupos por estado.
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
  const liveRuns = computed(() =>
    groups.value
      .flatMap((group) => group.entries)
      .map((entry) => ({ entry, activity: feed.liveActivityOf(entry.agent.id, active.itemId.value) }))
      .filter((run): run is LiveRun => run.activity !== undefined),
  )
  const quietGroups = computed(() => {
    const liveIds = new Set(liveRuns.value.map((run) => run.entry.agent.id))
    return groups.value
      .map((group) => ({ ...group, entries: group.entries.filter((entry) => !liveIds.has(entry.agent.id)) }))
      .filter((group) => group.entries.length > 0)
  })
  const statusLabel = computed(() => formatPendingStatusLabel(groups.value))

  return { agents, liveRuns, quietGroups, statusLabel }
}

export type PendingActivity = ReturnType<typeof usePendingActivity>
