import { computed } from 'vue'
import { defineStore } from 'pinia'
import { t } from '../../../i18n'
import { useNavigation } from '../../../shell/useNavigation'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../../channels/channelRouting'
import { useChannels } from '../../channels/useChannels'
import { belongsToThread } from '../../decisions/decisionThread'
import { useAttention } from '../../decisions/useAttention'
import type { Project } from '../../projects/projectsApi'
import { useProjects } from '../../projects/useProjects'
import { STATE_LABELS } from '../../team/agentStateStyle'
import type { Agent } from '../../team/events'
import { useFeed } from '../../team/useFeed'
import { useEphemeral } from '../ephemeral/useEphemeral'
import { useWorkHub } from '../useWorkHub'

interface WorkOrigin {
  projectId: number | null
  itemId: string | null
  channelId: number | null
  roomId?: string | null
}

export interface GlobalWorkItem extends WorkOrigin {
  key: string
  agent: Agent
  title: string
  detail: string
  project: Project | null
}

// O que espera o usuário e o que está rodando, em todos os projetos. Só aponta para a conversa de origem.
export const useGlobalWork = defineStore('globalWork', () => {
  const projects = useProjects()
  const channels = useChannels()
  const attention = useAttention()
  const feed = useFeed()
  const ephemeral = useEphemeral()
  const workHub = useWorkHub()
  const navigation = useNavigation()

  function threadOf({ projectId, itemId }: WorkOrigin) {
    return itemId === null ? undefined : workHub.threads.find((thread) => thread.projectId === projectId && belongsToThread(itemId, thread.itemId))
  }

  function placeOf(origin: WorkOrigin): string {
    if (origin.roomId) {
      const room = ephemeral.rooms.find((entry) => entry.id === origin.roomId)
      return room?.title || t('workHub.newThread')
    }
    if (origin.itemId !== null) return threadOf(origin)?.title ?? t('sidebar.now.card')
    const channelId = origin.channelId ?? GENERAL_CHANNEL_ID
    if (channelId === GENERAL_CHANNEL_ID) return `#${GENERAL_CHANNEL_NAME}`
    const channel = origin.projectId === projects.selected?.id ? channels.findById(channelId) : undefined
    return channel ? `#${channel.name}` : t('sidebar.now.channel')
  }

  function toItem(origin: WorkOrigin & { key: string; agent: Agent }, detail: string): GlobalWorkItem {
    return {
      key: origin.key,
      agent: origin.agent,
      projectId: origin.projectId,
      itemId: origin.itemId,
      channelId: origin.channelId,
      roomId: origin.roomId ?? null,
      title: placeOf(origin),
      detail,
      project: projects.projects.find((project) => project.id === origin.projectId) ?? null,
    }
  }

  const needsYou = computed(() => attention.waiting.map((request) => toItem(request, request.title)))
  const running = computed(() => [
    ...feed.running.map(({ projectId, agent, state, itemId, channelId }) =>
      toItem(
        { key: `${projectId}:${agent}`, agent, projectId, itemId: itemId ?? null, channelId: channelId ?? null },
        feed.stepLabelOf(agent, projectId) ?? STATE_LABELS[state],
      ),
    ),
    ...Object.entries(ephemeral.pendingByRoom).map(([roomId, turn]) => {
      const room = ephemeral.rooms.find((entry) => entry.id === roomId)
      return toItem(
        {
          key: `room:${roomId}:${turn.targetAgentId}`,
          agent: turn.targetAgentId,
          projectId: room?.projectId ?? null,
          itemId: null,
          channelId: null,
          roomId,
        },
        turn.activity?.currentStepLabel?.trim() || t('workHub.agentResponding'),
      )
    }),
  ])
  const runningElsewhere = computed(() =>
    running.value.filter((item) =>
      item.roomId
        ? !(navigation.workView.kind === 'room' && navigation.workView.roomId === item.roomId)
        : item.projectId !== projects.selected?.id,
    ).length,
  )

  function open(item: GlobalWorkItem): void {
    if (item.roomId) {
      navigation.openRoom(item.roomId)
      return
    }
    if (item.projectId === null) return navigation.goTo('inbox')
    if (item.itemId !== null) {
      void workHub.openThread({ projectId: item.projectId, itemId: threadOf(item)?.itemId ?? item.itemId })
      return
    }
    void workHub.openChannel(item.channelId || GENERAL_CHANNEL_NAME, item.projectId)
  }

  return { needsYou, running, runningElsewhere, open }
})
