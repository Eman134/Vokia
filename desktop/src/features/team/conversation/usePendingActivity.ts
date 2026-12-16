import { computed } from 'vue'
import { useBacklog } from '../../backlog/useBacklog'
import { useChannels } from '../../channels/useChannels'
import type { TurnActivity } from '../events'
import {
  filterPendingAgentsForScreen,
  formatPendingStatusLabel,
  groupPendingAgentsByState,
  isPendingState,
  type PendingAgentEntry,
} from '../pendingAgents'
import type { AgentProfile } from '../teamApi'
import { useFeed } from '../useFeed'
import { useRoster } from '../useRoster'
import type { ActiveThread } from './useActiveThread'
import type { ScreenTitle } from './useScreenTitle'

export interface LiveRun {
  entry: PendingAgentEntry
  activity: TurnActivity
}

// Agentes trabalhando na conversa aberta: os com atividade ao vivo ganham bloco próprio; os demais, grupos por estado.
export function usePendingActivity(active: ActiveThread, title: ScreenTitle) {
  const feed = useFeed()
  const roster = useRoster()
  const channels = useChannels()
  const backlog = useBacklog()

  // A cópia de um agente não está no elenco: aparece com o perfil do agente base, nome e papel da cópia.
  function copyAsAgent(copyId: string, baseAgent: string): AgentProfile {
    const base = roster.profileOf(baseAgent)
    const identity = { id: copyId, name: title.label.value, role: title.role.value }
    if (base) return { ...base, ...identity }
    return { ...identity, avatar: baseAgent, cli: '', model: '', command: '', builtin: false, extraInstructions: '', followDefaultLlm: true, fallback: [] }
  }

  const agents = computed<AgentProfile[]>(() => {
    const screen = feed.screen
    if (screen.kind === 'copy') return isPendingState(feed.stateOf(screen.copyId)) ? [copyAsAgent(screen.copyId, screen.baseAgent)] : []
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
