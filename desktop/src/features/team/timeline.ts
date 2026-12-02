import type {
  Agent,
  FeedNotice,
  FeedPermissionResult,
  FeedUsageLimitFailed,
  VokiaError,
  VokiaMessage,
  VokiaTaskResult,
  VokiaTurnContinuation,
} from './events'
import type { Channel } from '../channels/channelsApi'
import { channelOf, GENERAL_CHANNEL_ID, GENERAL_CHANNEL_NAME } from '../channels/channelRouting'
import { isAutomaticPermission } from './permissionSummary'

export type FeedEntry =
  | VokiaMessage
  | VokiaError
  | FeedNotice
  | FeedPermissionResult
  | VokiaTaskResult
  | FeedUsageLimitFailed
  | VokiaTurnContinuation

export type TimelineItem =
  | { type: 'entry'; start: number; entry: FeedEntry }
  | { type: 'group'; start: number; messages: VokiaMessage[] }
  | { type: 'permissions'; start: number; agent: Agent; results: FeedPermissionResult[] }

export function isBetweenAgents(message: VokiaMessage): boolean {
  return message.from !== 'user' && message.to !== 'user'
}

export type ConversationScreen =
  | { kind: 'all' }
  | { kind: 'agent'; agent: Agent }
  | { kind: 'copy'; copyId: string; baseAgent: Agent; number: number; itemId?: string | null; itemTitle?: string | null }
  | { kind: 'channel'; channel: number | typeof GENERAL_CHANNEL_NAME }
  | { kind: 'thread'; itemId: string; agent?: Agent; subItemId?: string }
  | { kind: 'triage' }
  | { kind: 'logs' }

export const ALL_SCREEN: ConversationScreen = { kind: 'all' }
export const ALL_SCREEN_LABEL = 'Todos'

export function entryInvolves(entry: FeedEntry, agent: Agent): boolean {
  switch (entry.type) {
    case 'message':
      return entry.from === agent || entry.to === agent
    case 'permission-result':
    case 'usage-limit-failed':
    case 'turn-continuation':
      return entry.agent === agent
    case 'task-result':
      return entry.agents.includes(agent)
    case 'notice':
    case 'error':
      return false
  }
}

function entryHasChannel(entry: FeedEntry, channels: readonly Channel[]): boolean {
  if (entry.type === 'message') {
    return channelOf(entry, channels) !== null
  }
  if (entry.type === 'task-result' || entry.type === 'usage-limit-failed' || entry.type === 'turn-continuation') {
    return (entry.channelId ?? null) !== null
  }
  return false
}

function belongsTo(itemId: string | null | undefined, itemIds: ReadonlySet<string>): boolean {
  return itemId != null && itemIds.has(itemId)
}

function threadParticipants(
  feed: readonly FeedEntry[],
  itemIds: ReadonlySet<string>,
  extraParticipants?: ReadonlySet<Agent>,
): Set<Agent> {
  const participants = new Set<Agent>(extraParticipants)
  for (const entry of feed) {
    if (entry.type === 'message' && belongsTo(entry.itemId, itemIds)) {
      if (entry.from !== 'user') participants.add(entry.from)
      if (entry.to !== 'user') participants.add(entry.to)
    } else if (entry.type === 'task-result' && belongsTo(entry.itemId, itemIds)) {
      for (const agent of entry.agents) participants.add(agent)
    }
  }
  return participants
}

function entryInThreads(entry: FeedEntry, itemIds: ReadonlySet<string>, participants: ReadonlySet<Agent>): boolean {
  if (
    entry.type === 'message' ||
    entry.type === 'task-result' ||
    entry.type === 'usage-limit-failed' ||
    entry.type === 'turn-continuation'
  ) {
    return belongsTo(entry.itemId, itemIds)
  }
  if (entry.type === 'permission-result') {
    return participants.has(entry.agent)
  }
  return false
}

function entriesOfItems(
  feed: readonly FeedEntry[],
  itemIds: ReadonlySet<string>,
  threadAgents?: ReadonlySet<Agent>,
): readonly FeedEntry[] {
  const participants = threadParticipants(feed, itemIds, threadAgents)
  return feed.filter((entry) => entryInThreads(entry, itemIds, participants))
}

// Rastreia delegações sem canal originadas pelo agente da tela (e cadeias no mesmo itemId)
// para exibir a resposta final ao usuário e consumir a pendência após a entrega.
function agentScreenEntries(
  feed: readonly FeedEntry[],
  agent: Agent,
  channels: readonly Channel[],
): readonly FeedEntry[] {
  const pendingByAgent = new Map<Agent, Set<string | null>>()
  const result: FeedEntry[] = []

  const addPending = (target: Agent, itemKey: string | null) => {
    let items = pendingByAgent.get(target)
    if (!items) {
      items = new Set<string | null>()
      pendingByAgent.set(target, items)
    }
    items.add(itemKey)
  }

  for (const entry of feed) {
    if (entryHasChannel(entry, channels)) continue

    if (entryInvolves(entry, agent)) {
      result.push(entry)
      if (entry.type === 'message' && entry.from === agent && entry.to !== 'user' && entry.to !== agent) {
        addPending(entry.to, entry.itemId ?? null)
      }
      continue
    }

    if (entry.type !== 'message' || entry.from === 'user') continue
    const itemKey = entry.itemId ?? null

    if (entry.to === 'user') {
      const pending = pendingByAgent.get(entry.from)
      if (pending?.has(itemKey)) {
        result.push(entry)
        pending.delete(itemKey)
      }
    } else if (pendingByAgent.get(entry.from)?.has(itemKey) && entry.to !== entry.from) {
      addPending(entry.to, itemKey)
    }
  }

  return result
}

// Filtra antes de agrupar: na tela de um agente, um grupo misto mostra só as mensagens dele (P4).
// Em #triagem, `triagingIds` são os cards em triagem e `threadAgents` os agentes ativos neles.
export function screenEntries(
  feed: readonly FeedEntry[],
  screen: ConversationScreen,
  channels: readonly Channel[],
  threadAgents?: ReadonlySet<Agent>,
  triagingIds: ReadonlySet<string> = new Set(),
): readonly FeedEntry[] {
  switch (screen.kind) {
    case 'all':
      return feed
    case 'agent':
      return agentScreenEntries(feed, screen.agent, channels)
    case 'copy':
      return feed.filter((entry) => entryInvolves(entry, screen.copyId) && !entryHasChannel(entry, channels))
    case 'channel':
      return feed.filter((entry) => entryInChannel(entry, screen.channel, channels))
    case 'thread': {
      const targetId = screen.subItemId ?? screen.itemId
      const items = entriesOfItems(feed, new Set([targetId]), threadAgents)
      return screen.agent ? items.filter((entry) => entryInvolves(entry, screen.agent!)) : items
    }
    case 'triage':
      return entriesOfItems(feed, triagingIds, threadAgents)
    case 'logs':
      return feed.filter((entry) => entry.type === 'error' || entry.type === 'usage-limit-failed')
  }
}

function entryHasItem(entry: FeedEntry): boolean {
  return (
    (entry.type === 'message' ||
      entry.type === 'task-result' ||
      entry.type === 'usage-limit-failed' ||
      entry.type === 'turn-continuation') &&
    entry.itemId != null
  )
}

function entryInChannel(entry: FeedEntry, target: number | typeof GENERAL_CHANNEL_NAME, channels: readonly Channel[]): boolean {
  if (entryHasItem(entry)) {
    return false
  }
  if (entry.type === 'task-result' || entry.type === 'usage-limit-failed' || entry.type === 'turn-continuation') {
    const channel = entry.channelId ?? null
    return target === GENERAL_CHANNEL_NAME ? channel === GENERAL_CHANNEL_ID : channel === target
  }
  if (entry.type === 'notice') {
    return target === GENERAL_CHANNEL_NAME
  }
  if (entry.type !== 'message') {
    return false
  }
  const channel = channelOf(entry, channels)
  return target === GENERAL_CHANNEL_NAME ? channel === GENERAL_CHANNEL_ID : channel === target
}

export function buildTimeline(feed: readonly FeedEntry[], includeErrors = false): TimelineItem[] {
  const items: TimelineItem[] = []
  feed.forEach((entry, index) => {
    // Erros vão para o canal #logs e popup da Actionbar, não para a conversa comum.
    if (entry.type === 'error' && !includeErrors) return
    const last = items.at(-1)
    if (entry.type === 'permission-result' && isAutomaticPermission(entry)) {
      if (last?.type === 'permissions' && last.agent === entry.agent) {
        last.results.push(entry)
      } else {
        items.push({ type: 'permissions', start: index, agent: entry.agent, results: [entry] })
      }
    } else if (entry.type !== 'message' || !isBetweenAgents(entry)) {
      items.push({ type: 'entry', start: index, entry })
    } else if (last?.type === 'group') {
      last.messages.push(entry)
    } else {
      items.push({ type: 'group', start: index, messages: [entry] })
    }
  })
  return items
}
