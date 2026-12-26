import { ref, watch } from 'vue'
import { defineStore } from 'pinia'
import type { Agent } from './events'
import { fetchAgentCopies, type AgentCopies, type AgentCopy } from './agentCopies'
import { useFeed } from './useFeed'
import { useProjectScopedLoad } from '../projects/useProjectScopedLoad'

export const useAgentCopies = defineStore('agentCopies', () => {
  const feed = useFeed()
  const groups = ref<AgentCopies[]>([])

  const load = useProjectScopedLoad(
    async (projectId, isCurrent) => {
      if (projectId === undefined) {
        groups.value = []
        return
      }
      try {
        const copies = await fetchAgentCopies(projectId)
        if (isCurrent()) groups.value = copies
      } catch (error) {
        if (isCurrent()) feed.feed.push({ type: 'error', message: error instanceof Error ? error.message : String(error) })
      }
    },
    { immediate: true },
  )

  function copiesOf(agent: Agent): AgentCopy[] {
    return groups.value.find((group) => group.agent === agent)?.copies ?? []
  }

  // Cópias surgem e somem com os turnos: recarrega também quando o estado de algum agente muda.
  watch(() => feed.states, () => void load(), { deep: true })

  return { copiesOf }
})
