import { computed } from 'vue'
import { t } from '../../../../i18n'
import { useNavigation } from '../../../../shell/useNavigation'
import { useBacklog } from '../../../backlog/useBacklog'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../../../channels/channelRouting'
import { useChannels } from '../../../channels/useChannels'
import { useProjects } from '../../../projects/useProjects'
import { usePrototypeEditor } from '../../../prototype/usePrototypeEditor'
import { roomTurnTarget } from '../../../workHub/ephemeral/roomTurnTarget'
import { useWorkHub } from '../../../workHub/useWorkHub'
import { DEFAULT_RECIPIENT } from '../../agents'
import { useTriageTarget } from '../../conversationComposer/useTriageTarget'
import { screenDestination } from '../../screenRecipient'
import { isScreenThreadDone } from '../../threadStatus'
import { useFeed } from '../../useFeed'
import { useRoster } from '../../useRoster'
import { useThreads } from '../../useThreads'
import type { VoiceCallTarget } from './voiceCallTarget'

export type CallAvailability = { target: VoiceCallTarget } | { target: null; reason: string }

// Destino de uma chamada iniciada agora: o protótipo ou a thread aberta; fora deles, Ember no canal da tela.
export function useCallTarget(roomCwd: () => string | null) {
  const navigation = useNavigation()
  const projects = useProjects()
  const editor = usePrototypeEditor()
  const workHub = useWorkHub()
  const feed = useFeed()
  const channels = useChannels()
  const roster = useRoster()
  const threads = useThreads()
  const backlog = useBacklog()
  const triage = useTriageTarget()

  function titleOf(itemId: string): string {
    return threads.find(itemId)?.title ?? backlog.items.find((item) => item.id === itemId)?.title ?? itemId
  }

  function channelLabel(channelId: number | null): string {
    return `#${channels.channels.find((channel) => channel.id === channelId)?.name ?? GENERAL_CHANNEL_NAME}`
  }

  function conversationDestination() {
    const inThread =
      navigation.conversationOpen &&
      (feed.screen.kind === 'thread' || (feed.screen.kind === 'triage' && triage.target.value !== null))
    return screenDestination(
      navigation.conversationOpen,
      feed.screen,
      channels.channels,
      roster.agents.map((profile) => profile.id),
      inThread ? null : DEFAULT_RECIPIENT,
      threads.screenAssignee,
      triage.target.value,
    )
  }

  const availability = computed<CallAvailability>(() => {
    const prototype = editor.barTarget
    const projectId = projects.selected?.id
    const destination = conversationDestination()
    if (prototype && projectId !== undefined) {
      return {
        target: {
          kind: 'prototype',
          agent: prototype.assignee ?? DEFAULT_RECIPIENT,
          place: prototype.title,
          projectId,
          channelId: destination.channelId ?? GENERAL_CHANNEL_ID,
          documentId: prototype.documentId,
          title: prototype.title,
          itemId: prototype.assignee ? undefined : null,
          originItemId: prototype.itemId ?? null,
          originRoomId: prototype.originRoomId ?? null,
        },
      }
    }
    const room = navigation.page === 'work-hub' ? workHub.selectedRoom : null
    if (room) {
      const agent = roomTurnTarget('', room, roster).targetAgentId
      return { target: { kind: 'room', agent, place: room.title, roomId: room.id, cwd: roomCwd() } }
    }
    if (projectId === undefined) return { target: null, reason: t('voiceCall.noProject') }
    const itemId = destination.itemId ?? null
    const threadDone =
      navigation.conversationOpen &&
      isScreenThreadDone(feed.screen, threads.find, (id) => backlog.items.find((item) => item.id === id)?.column)
    if (threadDone) return { target: null, reason: t('team.composer.threadCompletedPlaceholder') }
    return {
      target: {
        kind: 'conversation',
        agent: destination.to ?? DEFAULT_RECIPIENT,
        place: itemId === null ? channelLabel(destination.channelId) : titleOf(itemId),
        projectId,
        channelId: destination.channelId,
        itemId,
      },
    }
  })

  return { availability }
}
