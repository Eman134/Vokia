import { computed } from 'vue'
import { useNavigation } from '../../shell/useNavigation'
import { useProjects } from '../projects/useProjects'
import { useFeed } from '../team/useFeed'
import { DRAFT_ROOM_ID } from '../workHub/ephemeral/useEphemeral'
import { useWorkHub } from '../workHub/useWorkHub'

// Identifica a thread ativa na tela para que ActionBar e compositor compartilhem o mesmo modo de execução por thread.
export function useActiveExecutionThread() {
  const navigation = useNavigation()
  const projects = useProjects()
  const feed = useFeed()
  const workHub = useWorkHub()

  const threadKey = computed<string | null>(() => {
    if (navigation.page !== 'work-hub') return null
    if (navigation.workView.kind === 'room') {
      return `room:${navigation.workView.roomId}`
    }
    if (navigation.workView.kind === 'home') {
      return `room:${DRAFT_ROOM_ID}`
    }
    const projectId = projects.selected?.id ?? 0
    if (feed.screen.kind === 'thread') {
      return `thread:${projectId}:${feed.screen.itemId}`
    }
    if (feed.screen.kind === 'channel') {
      return `channel:${projectId}:${feed.screen.channel}`
    }
    return `triage:${projectId}`
  })

  const projectId = computed<number | null>(() => {
    if (navigation.page === 'work-hub' && navigation.workView.kind === 'room') {
      return workHub.selectedRoom?.projectId ?? null
    }
    if (navigation.page === 'work-hub' && navigation.workView.kind === 'home') {
      return workHub.draftRoom.projectId
    }
    return projects.selected?.id ?? null
  })

  return { threadKey, projectId }
}
