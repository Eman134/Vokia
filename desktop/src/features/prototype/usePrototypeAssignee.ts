import { computed, ref, watch, type Ref } from 'vue'
import { fetchArtifactVersions, type ArtifactDocument } from '../artifacts/artifactApi'
import { useProjects } from '../projects/useProjects'
import type { Agent } from '../team/events'
import { useRoster } from '../team/useRoster'

const USER_AUTHOR = 'user'

// Quem recebe o "Alterar": quem fez a última alteração; sem versões salvas, quem criou o protótipo.
export function usePrototypeAssignee(document: Ref<ArtifactDocument>) {
  const projects = useProjects()
  const roster = useRoster()
  const assignee = ref<Agent | null>(null)
  const picked = ref(false)
  const lastAuthor = ref<string | null>(null)

  function agentIdOf(author: string | null | undefined): Agent | null {
    if (!author || author === USER_AUTHOR) return null
    const wanted = author.toLowerCase()
    return roster.agents.find((a) => a.id.toLowerCase() === wanted || a.name.toLowerCase() === wanted)?.id ?? null
  }

  const defaultAssignee = computed(() => agentIdOf(lastAuthor.value) ?? agentIdOf(document.value.author) ?? roster.agents[0]?.id ?? null)

  async function loadLastAuthor(): Promise<void> {
    const projectId = projects.selected?.id
    if (!projectId) return
    try {
      const versions = await fetchArtifactVersions(projectId, document.value.id)
      lastAuthor.value = versions.find((version) => agentIdOf(version.author))?.author ?? null
    } catch {
      lastAuthor.value = null
    }
  }

  watch(defaultAssignee, (next) => {
    if (!picked.value) assignee.value = next
  }, { immediate: true })
  watch(() => [document.value.id, document.value.updatedAt], () => void loadLastAuthor(), { immediate: true })
  watch(() => document.value.id, () => (picked.value = false))

  function pick(next: Agent | null): void {
    assignee.value = next
    picked.value = true
  }

  return { assignee, pick, agentIdOf }
}
