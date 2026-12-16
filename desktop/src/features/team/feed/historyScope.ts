import { GENERAL_CHANNEL_NAME } from '../../channels/channelRouting'
import type { ClearConversationScope, LoadHistoryPageOptions } from '../../projects/projectsApi'
import type { ConversationScreen, FeedEntry } from '../timeline'

export type HistoryScope = { key: string } & LoadHistoryPageOptions

// Qual fatia do histórico do banco cada tela da conversa pagina; triagem e logs não paginam.
export function historyScopeFor(target: ConversationScreen): HistoryScope | null {
  switch (target.kind) {
    case 'all':
      return { key: 'all', scopeKind: 'all' }
    case 'channel':
      return target.channel === GENERAL_CHANNEL_NAME
        ? { key: 'general', scopeKind: 'general' }
        : { key: `channel:${target.channel}`, scopeKind: 'channel', channelId: target.channel }
    case 'thread': {
      const id = target.subItemId ?? target.itemId
      return { key: `thread:${id}`, scopeKind: 'thread', itemId: id }
    }
    case 'agent':
      return { key: `agent:${target.agent}`, scopeKind: 'agent', agent: target.agent }
    case 'copy':
      return { key: `agent:${target.copyId}`, scopeKind: 'agent', agent: target.copyId }
    default:
      return null
  }
}

// O que "limpar conversa" apaga no banco a partir da tela aberta; logs limpam tudo.
export function clearScopeFor(target: ConversationScreen, triagingIds: ReadonlySet<string>): ClearConversationScope {
  switch (target.kind) {
    case 'agent':
      return { kind: 'agent', agent: target.agent }
    case 'copy':
      return { kind: 'copy', agent: target.copyId }
    case 'channel':
      return target.channel === GENERAL_CHANNEL_NAME ? { kind: 'general' } : { kind: 'channel', channelId: target.channel }
    case 'thread':
      return { kind: 'thread', itemId: target.itemId }
    case 'triage':
      return { kind: 'triage', itemIds: [...triagingIds] }
    default:
      return { kind: 'all' }
  }
}

const MESSAGE_KEY_TEXT_CHARS = 64

function entryTime(entry: FeedEntry): number {
  return 'time' in entry ? entry.time : 0
}

function messageId(entry: FeedEntry): number {
  return entry.type === 'message' && typeof entry.id === 'number' ? entry.id : Number.MAX_SAFE_INTEGER
}

// Mensagem recém-chegada por evento ainda não tem id do banco: o conteúdo a identifica contra a cópia paginada.
function contentKey(entry: FeedEntry): string | null {
  if (entry.type !== 'message') return null
  return `msg:${entry.time}:${entry.from}:${entry.to}:${entry.itemId ?? ''}:${entry.channelId ?? ''}:${entry.text.slice(0, MESSAGE_KEY_TEXT_CHARS)}`
}

function identityKey(entry: FeedEntry): string {
  if (entry.type === 'message' && typeof entry.id === 'number') return `id:${entry.id}`
  if (entry.type === 'message') return contentKey(entry)!
  if (entry.type === 'task-result') return `tr:${entry.time}:${entry.itemId ?? ''}:${entry.objective}`
  return `other:${entry.type}:${entryTime(entry)}`
}

// Junta uma página do histórico ao feed sem repetir o que já está nele; devolve null quando nada é novo.
export function mergeHistoryPage(current: readonly FeedEntry[], incoming: readonly FeedEntry[]): FeedEntry[] | null {
  const seen = new Set<string>()
  for (const entry of current) {
    seen.add(identityKey(entry))
    const content = contentKey(entry)
    if (content !== null) seen.add(content)
  }
  const added: FeedEntry[] = []
  for (const entry of incoming) {
    const keys = [identityKey(entry), contentKey(entry) ?? identityKey(entry)]
    if (keys.some((key) => seen.has(key))) continue
    keys.forEach((key) => seen.add(key))
    added.push(entry)
  }
  if (added.length === 0) return null
  return [...added, ...current].sort((a, b) => entryTime(a) - entryTime(b) || messageId(a) - messageId(b))
}
