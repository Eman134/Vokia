import { computed, type Ref } from 'vue'
import { t } from '../../../i18n'
import { replicaOf } from '../agentCopies'
import { selectActiveAgents } from '../agents'
import type { Agent, AgentState } from '../events'
import { isPendingState, selectPendingAgents } from '../pendingAgents'
import type { AgentProfile } from '../teamApi'
import type { FeedEntry } from '../timeline'
import { useRoster } from '../useRoster'
import type { AgentStateMaps } from './useAgentStateMaps'

const WORKING_STATES: ReadonlySet<AgentState> = new Set(['thinking', 'sending'])

// Quem está pensando, enviando, ocupado ou esperando outro agente, para os indicadores da conversa e do painel.
export function useAgentPresence(maps: AgentStateMaps, feed: Ref<FeedEntry[]>) {
  const roster = useRoster()

  const thinkingAgent = computed<AgentProfile | undefined>(() => roster.agents.find((agent) => maps.stateOf(agent.id) === 'thinking'))
  const pendingAgent = computed<AgentProfile | undefined>(() => thinkingAgent.value ?? roster.agents.find((agent) => maps.stateOf(agent.id) === 'sending'))
  const pendingSince = computed<number | undefined>(() => (pendingAgent.value ? maps.stateSince.value[pendingAgent.value.id] : undefined))

  // Cópia de agente ainda fora do elenco ganha um perfil herdado do agente base para aparecer nos indicadores.
  function profileForUnknown(id: Agent): AgentProfile {
    const existing = roster.profileOf(id)
    if (existing) return existing
    const replica = replicaOf(id)
    const base = replica ? roster.profileOf(replica.base) : undefined
    return {
      id,
      name: roster.nameOf(id),
      role: base?.role ?? '',
      avatar: roster.avatarOf(id),
      cli: base?.cli ?? '',
      model: base?.model ?? '',
      command: base?.command ?? '',
      builtin: base?.builtin ?? false,
      extraInstructions: base?.extraInstructions ?? '',
      followDefaultLlm: base?.followDefaultLlm ?? true,
      fallback: base?.fallback ?? [],
    }
  }

  function unknownAgentsWhere(matches: (state: AgentState) => boolean): AgentProfile[] {
    const knownIds = new Set(roster.agents.map((agent) => agent.id))
    return Object.entries(maps.states.value)
      .filter(([id, state]) => !knownIds.has(id) && matches(state))
      .map(([id]) => profileForUnknown(id))
  }

  const pendingAgents = computed<AgentProfile[]>(() => [...selectPendingAgents(roster.agents, maps.states.value), ...unknownAgentsWhere(isPendingState)])
  const activeAgents = computed<AgentProfile[]>(() => [...selectActiveAgents(roster.agents, maps.states.value), ...unknownAgentsWhere((state) => state !== 'idle')])

  // Sem colega trabalhando no mesmo card, o alvo é o último agente a quem ele escreveu e que ainda trabalha.
  function lastAddresseeWorking(agent: Agent): Agent | undefined {
    for (let i = feed.value.length - 1; i >= 0; i -= 1) {
      const entry = feed.value[i]!
      if (entry.type === 'message' && entry.from === agent && entry.to !== 'user' && WORKING_STATES.has(maps.stateOf(entry.to))) return entry.to
    }
    return undefined
  }

  function waitingFor(agent: Agent): Agent[] {
    if (maps.stateOf(agent) !== 'waiting') return []
    const myItem = maps.stateItem.value[agent]
    const sameItem = Object.entries(maps.states.value)
      .filter(([other, state]) => other !== agent && WORKING_STATES.has(state) && myItem !== undefined && maps.stateItem.value[other] === myItem)
      .map(([other]) => other)
    if (sameItem.length > 0) return sameItem
    const addressee = lastAddresseeWorking(agent)
    return addressee === undefined ? [] : [addressee]
  }

  function waitingLabel(agent: Agent): string | undefined {
    const targets = waitingFor(agent)
    if (targets.length === 0) return undefined
    return t('panel.waitingFor', { name: targets.map((id) => roster.nameOf(id)).join(', ') })
  }

  return { thinkingAgent, pendingAgent, pendingSince, pendingAgents, activeAgents, waitingFor, waitingLabel }
}
