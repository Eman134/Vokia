import { t } from '../../i18n'
import type { AppPage } from '../../shell/railNav'
import { GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME, TRIAGE_CHANNEL_NAME } from '../channels/channelRouting'
import type { Channel } from '../channels/channelsApi'
import { DEFAULT_RECIPIENT } from './agents'
import type { Agent } from './events'
import type { ConversationScreen } from './timeline'

export const CONVERSATIONS_PAGE: AppPage = 'conversas'
export function generalScreenPlaceholder(): string {
  return t('team.screen.generalPlaceholder')
}
// #triagem só agrupa as threads em triagem: o que se escreve nela vai para #geral, como em qualquer conversa sem card.
export function triageScreenPlaceholder(): string {
  return t('team.screen.triagePlaceholder', { triage: TRIAGE_CHANNEL_NAME, general: GENERAL_CHANNEL_NAME })
}

// A tela aberta fica velha fora de Conversas; por isso o destino e o texto só valem nela.
export function screenAgent(page: AppPage | null, screen: ConversationScreen): Agent | null {
  if (page !== CONVERSATIONS_PAGE) return null
  if (screen.kind === 'agent') return screen.agent
  if (screen.kind === 'copy') return screen.copyId
  return null
}

export interface ScreenDestination {
  to: Agent | null
  channelId: number | null
  itemId?: string | null
}

export function channelRecipient(channel: Channel, rosterOrder: readonly Agent[]): Agent | null {
  if (channel.members.includes(DEFAULT_RECIPIENT)) return DEFAULT_RECIPIENT
  return rosterOrder.find((agent) => channel.members.includes(agent)) ?? null
}

export function screenChannel(
  page: AppPage | null,
  screen: ConversationScreen,
  channels: readonly Channel[],
): Channel | null {
  if (page !== CONVERSATIONS_PAGE || screen.kind !== 'channel' || screen.channel === GENERAL_CHANNEL_NAME) return null
  return channels.find((channel) => channel.id === screen.channel) ?? null
}

export interface TriageTarget {
  itemId: string
  agent: Agent | null
  label?: string
}

export function screenDestination(
  page: AppPage | null,
  screen: ConversationScreen,
  channels: readonly Channel[],
  rosterOrder: readonly Agent[],
  mention: Agent | null,
  threadAssignee: Agent | null = null,
  triageTarget: TriageTarget | null = null,
): ScreenDestination {
  if (page === CONVERSATIONS_PAGE && screen.kind === 'thread') {
    return {
      to: mention ?? screen.agent ?? threadAssignee ?? DEFAULT_RECIPIENT,
      channelId: null,
      itemId: screen.itemId,
    }
  }
  if (page === CONVERSATIONS_PAGE && screen.kind === 'triage' && triageTarget !== null) {
    return {
      to: mention ?? triageTarget.agent ?? DEFAULT_RECIPIENT,
      channelId: null,
      itemId: triageTarget.itemId,
    }
  }
  if (page === CONVERSATIONS_PAGE && screen.kind === 'channel' && screen.channel === GENERAL_CHANNEL_NAME) {
    return { to: mention ?? DEFAULT_RECIPIENT, channelId: GENERAL_CHANNEL_ID }
  }
  const channel = screenChannel(page, screen, channels)
  if (channel !== null) {
    if (mention !== null) {
      return { to: mention, channelId: channel.members.includes(mention) ? channel.id : null }
    }
    const to = channelRecipient(channel, rosterOrder)
    return to === null ? { to: null, channelId: null } : { to, channelId: channel.id }
  }
  const to = mention ?? screenAgent(page, screen)
  // Sem agente na tela (ActionBar fora de Conversas, tela Todos): o Ember atende em #geral e delega ao destino certo.
  return to === null ? { to: DEFAULT_RECIPIENT, channelId: GENERAL_CHANNEL_ID } : { to, channelId: null }
}

export function screenPlaceholder(
  page: AppPage | null,
  screen: ConversationScreen,
  nameOf: (agent: Agent) => string,
  channels: readonly Channel[] = [],
  rosterOrder: readonly Agent[] = [],
  threadTitle?: string,
  triageTarget?: TriageTarget | null,
  threadAssignee: Agent | null = null,
): string | undefined {
  if (page !== CONVERSATIONS_PAGE) return undefined
  if (screen.kind === 'thread') {
    const agent = screen.agent ?? threadAssignee
    if (agent) {
      return threadTitle
        ? t('team.screen.threadAgentTitle', { agent: nameOf(agent), title: threadTitle })
        : t('team.screen.threadAgent', { agent: nameOf(agent) })
    }
    return threadTitle ? t('team.screen.threadTitle', { title: threadTitle }) : t('team.screen.thread')
  }
  if (screen.kind === 'logs') return t('team.screen.logsReadOnly')
  if (screen.kind === 'agent') return t('team.screen.agent', { agent: nameOf(screen.agent) })
  if (screen.kind === 'copy') return t('team.screen.copy', { agent: nameOf(screen.baseAgent), number: screen.number })
  const channel = screenChannel(page, screen, channels)
  if (channel !== null) {
    const to = channelRecipient(channel, rosterOrder)
    return to === null
      ? t('team.screen.channel', { channel: channel.name })
      : t('team.screen.channelTo', { channel: channel.name, agent: nameOf(to) })
  }
  if (screen.kind === 'triage') {
    if (triageTarget) {
      const targetName = triageTarget.agent ? nameOf(triageTarget.agent) : t('team.screen.triageLeader')
      return t('team.screen.triageWith', { agent: targetName, target: triageTarget.label ?? triageTarget.itemId })
    }
    return triageScreenPlaceholder()
  }
  return screen.kind === 'channel' && screen.channel === GENERAL_CHANNEL_NAME ? generalScreenPlaceholder() : undefined
}
