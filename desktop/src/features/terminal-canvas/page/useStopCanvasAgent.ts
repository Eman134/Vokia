import { ref } from 'vue'
import { useProjects } from '../../projects/useProjects'
import type { Agent } from '../../team/events'
import { stopAgentTurn } from '../../team/teamApi'

export function useStopCanvasAgent() {
  const projects = useProjects()
  const stoppingAgents = ref<Set<Agent>>(new Set())

  function mark(agentId: Agent, stopping: boolean): void {
    const next = new Set(stoppingAgents.value)
    if (stopping) next.add(agentId)
    else next.delete(agentId)
    stoppingAgents.value = next
  }

  async function stopCanvasAgent(taskId: string, agentId: Agent): Promise<void> {
    const projectId = projects.selected?.id
    if (projectId === undefined || stoppingAgents.value.has(agentId)) return
    mark(agentId, true)
    try {
      await stopAgentTurn(projectId, agentId, taskId)
    } finally {
      mark(agentId, false)
    }
  }

  return { stoppingAgents, stopCanvasAgent }
}
