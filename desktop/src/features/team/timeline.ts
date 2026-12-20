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
import { runTitleOf } from '../backlog/runPrompt'
import type { LinkedArtifact } from './taskCard/taskCardApi'

export type FeedEntry =
  | VokiaMessage
  | VokiaError
  | FeedNotice
  | FeedPermissionResult
  | VokiaTaskResult
  | FeedUsageLimitFailed
  | VokiaTurnContinuation

export type TimelineItem =
  | { type: 'entry'; key: string; entry: FeedEntry }
  | { type: 'group'; key: string; messages: VokiaMessage[] }
  | { type: 'permissions'; key: string; agent: Agent; results: FeedPermissionResult[] }
  | { type: 'task-run'; key: string; executionId: number }
  | { type: 'artifact'; key: string; artifact: LinkedArtifact }
  | { type: 'decision'; key: string; decisionId: number }

// Item que não vem do feed (card de execução, artefato gerado, decisão): entra na linha do tempo pela hora dele.
export type TimelineExtra =
  | { time: number; item: { type: 'task-run'; key: string; executionId: number } }
  | { time: number; item: { type: 'artifact'; key: string; artifact: LinkedArtifact } }
  | { time: number; item: { type: 'decision'; key: string; decisionId: number }; agent?: Agent }

export interface ExecutionWindow {
  id: number
  startedAt: number
  endedAt: number | null
}

// O pedido de execução sai logo depois de o card entrar em andamento, mas os relógios do app e do banco
// podem divergir por alguns instantes; o término fecha o card antes do último cartão de resultado chegar.
const EXECUTION_START_GRACE_MS = 5_000
const EXECUTION_END_GRACE_MS = 5_000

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

function entryTime(entry: FeedEntry): number | undefined {
  return entry.type === 'error' ? undefined : entry.time
}

function windowOf(time: number, windows: readonly ExecutionWindow[]): ExecutionWindow | undefined {
  return windows.find(
    (window) =>
      time >= window.startedAt - EXECUTION_START_GRACE_MS &&
      (window.endedAt === null || time <= window.endedAt + EXECUTION_END_GRACE_MS),
  )
}

// O que é andamento da execução e não conversa com o usuário: o card mostra isso em Detalhes.
function isExecutionNoise(entry: FeedEntry): boolean {
  switch (entry.type) {
    case 'message':
      return isBetweenAgents(entry) || (entry.from === 'user' && runTitleOf(entry.text) !== undefined)
    case 'task-result':
    case 'turn-continuation':
      return true
    default:
      return false
  }
}

export interface ThreadPartition {
  visible: FeedEntry[]
  absorbed: Map<number, FeedEntry[]>
}

// Separa a thread de um card: o andamento de cada execução vai para o card dela; o resto fica na conversa.
export function partitionThread(entries: readonly FeedEntry[], windows: readonly ExecutionWindow[]): ThreadPartition {
  const visible: FeedEntry[] = []
  const absorbed = new Map<number, FeedEntry[]>()
  for (const entry of entries) {
    const time = entryTime(entry)
    const window = time === undefined || !isExecutionNoise(entry) ? undefined : windowOf(time, windows)
    if (window === undefined) {
      visible.push(entry)
    } else {
      absorbed.set(window.id, [...(absorbed.get(window.id) ?? []), entry])
    }
  }
  return { visible, absorbed }
}

export function executionExtras(windows: readonly ExecutionWindow[], artifacts: readonly LinkedArtifact[]): TimelineExtra[] {
  const runs: TimelineExtra[] = windows.map((window) => ({
    time: window.startedAt - EXECUTION_START_GRACE_MS,
    item: { type: 'task-run', key: `run-${window.id}`, executionId: window.id },
  }))
  const produced: TimelineExtra[] = artifacts.map((artifact) => ({
    time: artifact.createdAt,
    item: { type: 'artifact', key: `artifact-${artifact.id}`, artifact },
  }))
  return [...runs, ...produced].sort((a, b) => a.time - b.time)
}

function stableEntryKey(entry: FeedEntry, occurrence: Map<string, number>): string {
  let base: string
  switch (entry.type) {
    case 'message':
      base =
        typeof entry.id === 'number'
          ? `msg-id-${entry.id}`
          : `msg-${entry.time}-${entry.from}-${entry.to}`
      break
    case 'task-result':
      base = `tr-${entry.time}-${entry.itemId ?? ''}`
      break
    case 'permission-result':
      base = `perm-${entry.time}-${entry.agent}`
      break
    case 'turn-continuation':
      base = `cont-${entry.time}-${entry.agent}`
      break
    case 'usage-limit-failed':
      base = `limit-${entry.time}-${entry.agent}`
      break
    case 'notice':
      base = `notice-${entry.time}`
      break
    case 'error':
      base = `error-${entry.message.slice(0, 48)}`
      break
  }
  const count = (occurrence.get(base) ?? 0) + 1
  occurrence.set(base, count)
  return count === 1 ? base : `${base}#${count}`
}

export function buildTimeline(
  feed: readonly FeedEntry[],
  includeErrors = false,
  extras: readonly TimelineExtra[] = [],
): TimelineItem[] {
  const items: TimelineItem[] = []
  const occurrence = new Map<string, number>()
  let nextExtra = 0
  const flushExtrasUntil = (time: number, entry?: FeedEntry): TimelineItem[] => {
    const afterEntry: TimelineItem[] = []
    while (nextExtra < extras.length) {
      const extra = extras[nextExtra]!
      const isDecision = extra.item.type === 'decision'
      const due = isDecision ? extra.time < time : extra.time <= time
      if (!due) break
      if (
        extra.item.type === 'decision' &&
        'agent' in extra &&
        extra.agent !== undefined &&
        entry?.type === 'message' &&
        entry.to === 'user' &&
        entry.from === extra.agent
      ) {
        afterEntry.push(extra.item)
      } else {
        items.push(extra.item)
      }
      nextExtra += 1
    }
    return afterEntry
  }
  feed.forEach((entry) => {
    // Erros vão para o canal #logs e popup da Actionbar, não para a conversa comum.
    if (entry.type === 'error' && !includeErrors) return
    const time = entryTime(entry)
    const afterEntry = time !== undefined ? flushExtrasUntil(time, entry) : []
    const last = items.at(-1)
    if (entry.type === 'permission-result' && isAutomaticPermission(entry)) {
      if (last?.type === 'permissions' && last.agent === entry.agent) {
        last.results.push(entry)
      } else {
        items.push({ type: 'permissions', key: stableEntryKey(entry, occurrence), agent: entry.agent, results: [entry] })
      }
    } else if (entry.type !== 'message' || !isBetweenAgents(entry)) {
      items.push({ type: 'entry', key: stableEntryKey(entry, occurrence), entry })
    } else if (last?.type === 'group') {
      last.messages.push(entry)
    } else {
      items.push({ type: 'group', key: stableEntryKey(entry, occurrence), messages: [entry] })
    }
    if (afterEntry.length > 0) items.push(...afterEntry)
  })
  flushExtrasUntil(Number.POSITIVE_INFINITY)
  return items
}
