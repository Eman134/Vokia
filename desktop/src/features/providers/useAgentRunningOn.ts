import { ref } from 'vue'
import { defineStore } from 'pinia'
import { onEvent } from '../team/eventRegistry'
import type { Agent } from '../team/events'

export interface RunningOn {
  cli: string
  model: string
}

// Candidato que de fato executa o turno do agente (pode ser o substituto de um fallback); some quando o agente fica ocioso.
export const useAgentRunningOn = defineStore('agent-running-on', () => {
  const byAgent = ref<Record<string, RunningOn>>({})

  function of(agent: Agent): RunningOn | undefined {
    return byAgent.value[agent]
  }

  function clear(agent: Agent): void {
    if (!(agent in byAgent.value)) return
    const next = { ...byAgent.value }
    delete next[agent]
    byAgent.value = next
  }

  return { byAgent, of, set: (agent: Agent, running: RunningOn) => (byAgent.value = { ...byAgent.value, [agent]: running }), clear }
})

export function registerAgentRunningOnEvents(): void {
  onEvent('agent-running-on', (event) => useAgentRunningOn().set(event.agent, { cli: event.cli, model: event.model }))
  onEvent('agent-state', (event) => {
    if (event.state === 'idle') useAgentRunningOn().clear(event.agent)
  })
}
