import { computed } from 'vue'
import { useI18n } from 'vue-i18n'
import { COLUMN_LABEL, type BacklogColumn } from '../../backlog/backlogTypes'
import { useBacklog } from '../../backlog/useBacklog'
import { GENERAL_CHANNEL_NAME, LOGS_CHANNEL_NAME, TRIAGE_CHANNEL_NAME } from '../../channels/channelRouting'
import { useChannels } from '../../channels/useChannels'
import { agentName } from '../agents'
import { currentStage } from '../taskCard/taskRunView'
import { useFeed } from '../useFeed'
import { useRoster } from '../useRoster'
import type { ActiveThread } from './useActiveThread'
import type { ThreadRunCards } from './useThreadRunCards'

const CHANNEL_PREFIX = '#'
const ROLE_SEPARATOR = ' · '
const SPECIAL_CHANNELS = new Set([GENERAL_CHANNEL_NAME, TRIAGE_CHANNEL_NAME, LOGS_CHANNEL_NAME])

// Título e subtítulo do cabeçalho da conversa, conforme o tipo de tela (agente, cópia, canal, thread, triagem, logs).
export function useScreenTitle(active: ActiveThread, runCards: ThreadRunCards) {
  const { t } = useI18n()
  const feed = useFeed()
  const roster = useRoster()
  const channels = useChannels()
  const backlog = useBacklog()

  // Canal criado pelo usuário: os fixos (geral, triagem, logs) não mostram participantes nem selo de arquivado.
  const customChannel = computed(() => {
    const screen = feed.screen
    if (screen.kind !== 'channel' || screen.channel === GENERAL_CHANNEL_NAME) return null
    const found = channels.findById(screen.channel)
    return found && !SPECIAL_CHANNELS.has(found.name) ? found : null
  })

  // Com etapa ainda pendente no card vivo, "em revisão" no backlog continua aparecendo como "em andamento".
  const threadColumn = computed<BacklogColumn | undefined>(() => {
    const raw = active.target.value?.column
    if (feed.screen.kind !== 'thread' || !raw) return undefined
    const live = runCards.live.value
    return raw === 'In review' && live && currentStage(live) ? 'In progress' : raw
  })

  function channelLabel(channel: number | typeof GENERAL_CHANNEL_NAME): string {
    const name = channel === GENERAL_CHANNEL_NAME ? GENERAL_CHANNEL_NAME : channels.findById(channel)?.name
    return name ? `${CHANNEL_PREFIX}${name}` : t('team.allScreenLabel')
  }

  const label = computed(() => {
    const screen = feed.screen
    switch (screen.kind) {
      case 'agent':
        return agentName(screen.agent)
      case 'copy':
        return `${agentName(screen.baseAgent)} ${screen.number}`
      case 'channel':
        return channelLabel(screen.channel)
      case 'thread':
        return active.subthread.value?.title ?? active.thread.value?.title ?? t('team.threadFallbackLabel')
      case 'triage':
        return `${CHANNEL_PREFIX}${TRIAGE_CHANNEL_NAME}`
      case 'logs':
        return `${CHANNEL_PREFIX}${LOGS_CHANNEL_NAME}`
      default:
        return t('team.allScreenLabel')
    }
  })

  const role = computed(() => {
    const screen = feed.screen
    switch (screen.kind) {
      case 'agent':
        return roster.profileOf(screen.agent)?.role ?? ''
      case 'copy':
        if (!screen.itemId) return roster.profileOf(screen.baseAgent)?.role ?? ''
        return screen.itemTitle ? `${screen.itemId}${ROLE_SEPARATOR}${screen.itemTitle}` : screen.itemId
      case 'thread': {
        const column = threadColumn.value ? COLUMN_LABEL[threadColumn.value] : ''
        return screen.agent ? `${column}${ROLE_SEPARATOR}${agentName(screen.agent)}` : column
      }
      case 'triage':
        return backlog.triagingIds.size === 0 ? t('team.triageNone') : t('team.triageCount', { count: backlog.triagingIds.size })
      case 'logs':
        return t('team.logsSubtitle')
      default:
        return ''
    }
  })

  return { customChannel, label, role }
}

export type ScreenTitle = ReturnType<typeof useScreenTitle>
