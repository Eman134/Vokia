import { ref } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../i18n'
import { useNavigation } from '../../shell/useNavigation'
import { useProjects } from '../projects/useProjects'
import type { Project } from '../projects/projectsApi'
import { useFeed } from '../team/useFeed'
import { scanProjectGraph } from './learningApi'

export const useGraphScan = defineStore('graphScan', () => {
  const navigation = useNavigation()
  const projectsStore = useProjects()
  const feed = useFeed()

  const scanningProjectId = ref<number | null>(null)
  const scanningProjectName = ref<string | null>(null)
  const lastResult = ref<{ projectId: number; text: string } | null>(null)
  const lastError = ref<{ projectId: number; text: string } | null>(null)

  function clearFeedback(): void {
    lastResult.value = null
    lastError.value = null
  }

  async function startScan(project: Project): Promise<void> {
    if (scanningProjectId.value !== null) return
    scanningProjectId.value = project.id
    scanningProjectName.value = project.name
    lastResult.value = null
    lastError.value = null

    try {
      if (projectsStore.selected?.id !== project.id) {
        await projectsStore.select(project.id)
      }
      feed.showScreen({ kind: 'all' })
      navigation.goTo('conversas')
      feed.notify(t('memory.graphScan.started', { name: project.name }))

      const outcome = await scanProjectGraph(project.id)
      const summary = t('memory.graphScan.completed', {
        name: project.name,
        agent: outcome.agent,
        memories: outcome.createdMemories,
        files: outcome.linkedFiles,
      })
      lastResult.value = { projectId: project.id, text: summary }
      feed.notify(summary)
    } catch (cause) {
      const message = cause instanceof Error ? cause.message : String(cause)
      lastError.value = { projectId: project.id, text: message }
      feed.notify(message)
    } finally {
      scanningProjectId.value = null
      scanningProjectName.value = null
    }
  }

  return {
    scanningProjectId,
    scanningProjectName,
    lastResult,
    lastError,
    clearFeedback,
    startScan,
  }
})
