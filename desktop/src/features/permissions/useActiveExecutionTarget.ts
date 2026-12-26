import { computed } from 'vue'
import { useNavigation } from '../../shell/useNavigation'
import { GENERAL_CHANNEL_ID } from '../channels/channelRouting'
import { useProjects } from '../projects/useProjects'
import { useTriageTarget } from '../team/conversationComposer/useTriageTarget'
import { useFeed } from '../team/useFeed'
import { DRAFT_ROOM_ID } from '../workHub/ephemeral/useEphemeral'
import { useWorkHub } from '../workHub/useWorkHub'
import { roomExecutionTarget, type ExecutionTarget } from './executionTarget'

// Tela aberta, para a ActionBar e o compositor compartilharem o mesmo modo de execução.
export function useActiveExecutionTarget() {
  const navigation = useNavigation()
  const projects = useProjects()
  const feed = useFeed()
  const workHub = useWorkHub()
  const triage = useTriageTarget()

  const projectId = computed<number | null>(() => {
    if (navigation.page === 'work-hub' && navigation.workView.kind === 'room') return workHub.selectedRoom?.projectId ?? null
    if (navigation.page === 'work-hub' && navigation.workView.kind === 'home') return workHub.draftRoom.projectId
    return projects.selected?.id ?? null
  })

  const target = computed<ExecutionTarget | null>(() => {
    if (navigation.page === 'work-hub') {
      if (navigation.workView.kind === 'room') return roomExecutionTarget(navigation.workView.roomId, projectId.value)
      if (navigation.workView.kind === 'home') return roomExecutionTarget(DRAFT_ROOM_ID, projectId.value)
    }
    if (projectId.value === null) return null
    return { projectId: projectId.value, ...screenScope() }
  })

  // Acompanha o destino da mensagem: na triagem é o card escolhido; sem canal próprio, o #geral.
  function screenScope(): Pick<ExecutionTarget, 'itemId' | 'channelId'> {
    const screen = feed.screen
    if (screen.kind === 'thread') return { itemId: screen.subItemId ?? screen.itemId }
    if (screen.kind === 'triage' && triage.target.value !== null) return { itemId: triage.target.value.itemId }
    if (screen.kind === 'channel' && typeof screen.channel === 'number') return { channelId: screen.channel }
    return { channelId: GENERAL_CHANNEL_ID }
  }

  return { target, projectId }
}
