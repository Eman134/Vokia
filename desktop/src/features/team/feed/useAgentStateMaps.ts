import { computed, ref } from 'vue'
import { useProjects } from '../../projects/useProjects'
import type { Agent, AgentState, VokiaAgentState } from '../events'
import { projectAgentKey, splitProjectAgentKey } from '../projectAgentKey'

const IDLE: AgentState = 'idle'

// Estado de cada agente por projeto (chave "projeto:agente") e o global, vistos pelo projeto aberto.
export interface RunningAgent {
  projectId: number
  agent: Agent
  state: AgentState
  itemId: string | undefined
  channelId: number | undefined
}

export function useAgentStateMaps() {
  const projects = useProjects()
  const statesByKey = ref<Record<string, AgentState>>({})
  const stateSinceByKey = ref<Record<string, number>>({})
  const stateItemByKey = ref<Record<string, string | undefined>>({})
  const stateChannelByKey = ref<Record<string, number | undefined>>({})
  const globalStates = ref<Record<Agent, AgentState>>({})
  const globalStateSince = ref<Partial<Record<Agent, number>>>({})
  const globalStateItem = ref<Record<Agent, string | undefined>>({})

  // O global vale para todo projeto; o do projeto aberto se sobrepõe a ele.
  function forSelectedProject<T>(byKey: Record<string, T>, globalMap: Record<string, T>): Record<string, T> {
    const projectId = projects.selected?.id ?? null
    const scoped: Record<string, T> = { ...globalMap }
    if (projectId === null) return scoped
    const prefix = `${projectId}:`
    for (const [key, value] of Object.entries(byKey)) {
      if (key.startsWith(prefix)) scoped[key.slice(prefix.length)] = value
    }
    return scoped
  }

  const states = computed<Record<Agent, AgentState>>(() => forSelectedProject(statesByKey.value, globalStates.value))
  const stateSince = computed<Partial<Record<Agent, number>>>(() => forSelectedProject(stateSinceByKey.value, globalStateSince.value as Record<string, number>))
  const stateItem = computed<Record<Agent, string | undefined>>(() => forSelectedProject(stateItemByKey.value, globalStateItem.value))
  const stateChannel = computed<Record<Agent, number | undefined>>(() => forSelectedProject(stateChannelByKey.value, {}))

  const running = computed<RunningAgent[]>(() =>
    Object.entries(statesByKey.value)
      .filter(([, state]) => state !== IDLE)
      .map(([key, state]) => {
        const { projectId, agent } = splitProjectAgentKey(key)
        return { projectId, agent, state, itemId: stateItemByKey.value[key], channelId: stateChannelByKey.value[key] }
      }),
  )

  function stateOf(agent: Agent): AgentState {
    return states.value[agent] ?? IDLE
  }

  function itemOf(agent: Agent): string | undefined {
    return stateItem.value[agent]
  }

  function sinceOf(agent: Agent): number | undefined {
    return stateSince.value[agent]
  }

  function sinceFor(agent: Agent, projectId: number): number | undefined {
    return stateSinceByKey.value[projectAgentKey(projectId, agent)]
  }

  function activeAgentsForItems(itemIds: ReadonlySet<string>): Set<Agent> {
    const agents = new Set<Agent>()
    for (const [agent, agentItemId] of Object.entries(stateItem.value)) {
      if (agentItemId !== undefined && itemIds.has(agentItemId) && stateOf(agent) !== IDLE) agents.add(agent)
    }
    return agents
  }

  function setOrDrop<T>(map: Record<string, T | undefined>, key: string, value: T | undefined, state: AgentState): void {
    if (state === IDLE || value === undefined) delete map[key]
    else map[key] = value
  }

  function recordGlobal({ agent, state, itemId }: VokiaAgentState): void {
    if ((globalStates.value[agent] ?? IDLE) !== state || globalStateItem.value[agent] !== itemId) globalStateSince.value[agent] = Date.now()
    globalStates.value[agent] = state
    setOrDrop(globalStateItem.value, agent, itemId, state)
  }

  function record(event: VokiaAgentState): void {
    if (event.projectId === null) {
      recordGlobal(event)
      return
    }
    const { agent, state, itemId, channelId, projectId } = event
    const key = projectAgentKey(projectId, agent)
    if ((statesByKey.value[key] ?? IDLE) !== state || stateItemByKey.value[key] !== itemId) stateSinceByKey.value[key] = Date.now()
    statesByKey.value[key] = state
    setOrDrop(stateChannelByKey.value, key, channelId, state)
    setOrDrop(stateItemByKey.value, key, itemId, state)
  }

  function restartSince(projectId: number | null, agent: Agent): void {
    if (projectId === null) {
      globalStateSince.value[agent] = Date.now()
      return
    }
    stateSinceByKey.value[projectAgentKey(projectId, agent)] = Date.now()
  }

  return { states, stateSince, stateItem, stateChannel, stateOf, itemOf, sinceOf, sinceFor, activeAgentsForItems, running, record, restartSince }
}

export type AgentStateMaps = ReturnType<typeof useAgentStateMaps>
