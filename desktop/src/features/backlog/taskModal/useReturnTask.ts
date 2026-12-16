import { useFeed } from '../../team/useFeed'
import { returnTask } from '../backlogApi'
import { useBacklog } from '../useBacklog'

// Devolve o card ao líder com uma instrução; a falha aparece no feed em vez de sumir.
export function useReturnTask() {
  const backlog = useBacklog()
  const feed = useFeed()

  return async function send(itemId: string, instruction: string): Promise<void> {
    const projectId = backlog.loadedProjectId
    if (projectId === null) return
    try {
      await returnTask(projectId, itemId, instruction)
    } catch (error) {
      feed.feed.push({ type: 'error', message: error instanceof Error ? error.message : String(error) })
    }
  }
}
