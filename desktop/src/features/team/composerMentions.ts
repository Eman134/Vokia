import { normalizeName, useRoster } from './useRoster'
import type { Agent } from './events'
import { escapeRegExp } from './agentMentions'
import { findArtifactTokens, findFileTokens, findGroupTokens, TOKEN_PREFIX_LENGTH } from './draftTokens'
import type { MessageRefSpan } from './messageRef'
import type { BacklogItem } from '../backlog/backlogTypes'
import type { Attachment } from '../attachments/attachmentsApi'

export const MENTION_TRIGGER = '@'
export const TASK_MENTION_TRIGGER = '#'

export interface TriggerMatch {
  start: number
  query: string
}

export interface MentionSpan {
  start: number
  end: number
  agent: Agent
}

export interface TaskMentionSpan {
  start: number
  end: number
  itemId: string
  label: string
}

export interface AttachmentMentionSpan {
  start: number
  end: number
  attachmentId: string
  name: string
}

export interface FileMentionSpan {
  start: number
  end: number
  path: string
  token: boolean
}

export function findTrigger(text: string, caret: number, trigger: string): TriggerMatch | null {
  const match = new RegExp(`(?:^|\\s)${escapeRegExp(trigger)}([\\p{L}\\p{N}_./-]*)$`, 'u').exec(text.slice(0, caret))
  if (match === null) {
    return null
  }
  const query = match[1]
  return { start: match.index + match[0].length - query.length - trigger.length, query }
}

export function mentionSpans(text: string, confirmed: ReadonlySet<Agent>): MentionSpan[] {
  const normalizedText = normalizeName(text)
  return useRoster().agents.filter((agent) => confirmed.has(agent.id))
    .flatMap((agent) =>
      [...normalizedText.matchAll(new RegExp(`(?<=^|\\s)${MENTION_TRIGGER}${normalizeName(agent.name)}(?!\\p{L})`, 'gu'))].map((match) => ({
        start: match.index,
        end: match.index + match[0].length,
        agent: agent.id,
      })),
    )
    .sort((a, b) => a.start - b.start)
}

export interface MentionSegment {
  text: string
  agent: Agent | null
}

export function mentionSegments(text: string, spans: readonly MentionSpan[]): MentionSegment[] {
  const segments: MentionSegment[] = []
  let cursor = 0
  for (const span of spans) {
    segments.push({ text: text.slice(cursor, span.start), agent: null })
    segments.push({ text: text.slice(span.start, span.end), agent: span.agent })
    cursor = span.end
  }
  segments.push({ text: text.slice(cursor), agent: null })
  return segments
}

export function replaceTrigger(
  text: string,
  match: TriggerMatch,
  caret: number,
  token: string,
): { text: string; caret: number } {
  return {
    text: text.slice(0, match.start) + token + text.slice(caret),
    caret: match.start + token.length,
  }
}

export function insertMention(
  text: string,
  match: TriggerMatch,
  caret: number,
  name: string,
): { text: string; caret: number } {
  return replaceTrigger(text, match, caret, `${MENTION_TRIGGER}${name} `)
}

export function findTaskTrigger(text: string, caret: number): TriggerMatch | null {
  const match = new RegExp(`(?:^|\\s)${escapeRegExp(TASK_MENTION_TRIGGER)}([\\p{L}\\p{N}_-]*)$`, 'u').exec(
    text.slice(0, caret),
  )
  if (match === null) {
    return null
  }
  const query = match[1]
  return { start: match.index + match[0].length - query.length - TASK_MENTION_TRIGGER.length, query }
}

export function insertTaskMention(
  text: string,
  match: TriggerMatch,
  caret: number,
  identifier: string,
): { text: string; caret: number } {
  return replaceTrigger(text, match, caret, `${TASK_MENTION_TRIGGER}${identifier} `)
}

export function findTaskMentions(text: string, items: readonly BacklogItem[]): TaskMentionSpan[] {
  if (items.length === 0 || !text.includes(TASK_MENTION_TRIGGER)) {
    return []
  }
  const byKey = new Map<string, { itemId: string; label: string }>()
  for (const item of items) {
    const label = item.publicId ?? item.id
    byKey.set(item.id.toLowerCase(), { itemId: item.id, label })
    if (item.publicId) {
      byKey.set(item.publicId.toLowerCase(), { itemId: item.id, label })
    }
  }
  const spans: TaskMentionSpan[] = []
  const regex = new RegExp(`(?<=^|\\s)${escapeRegExp(TASK_MENTION_TRIGGER)}([\\p{L}\\p{N}_-]+)(?![\\p{L}\\p{N}_-])`, 'gu')
  for (const match of text.matchAll(regex)) {
    const key = match[1].toLowerCase()
    const resolved = byKey.get(key)
    if (resolved) {
      spans.push({
        start: match.index,
        end: match.index + match[0].length,
        itemId: resolved.itemId,
        label: resolved.label,
      })
    }
  }
  return spans
}

export type HighlightSegment =
  | { kind: 'text'; text: string }
  | { kind: 'agent'; text: string; agent: Agent }
  | { kind: 'task'; text: string; itemId: string }
  | { kind: 'attachment'; text: string; attachmentId: string; name: string }
  | { kind: 'file'; text: string; path: string; token: boolean }
  | { kind: 'artifact'; text: string; artifactId: string }
  | { kind: 'group'; text: string; groupId: string }
  | { kind: 'message'; text: string; time: number }

export function findFileMentions(text: string): FileMentionSpan[] {
  const spans: FileMentionSpan[] = findFileTokens(text).map(({ start, end, value }) => ({ start, end, path: value, token: true }))
  const add = (start: number, length: number, path: string): void => {
    const end = start + length
    if (!spans.some((span) => start < span.end && end > span.start)) spans.push({ start, end, path, token: false })
  }
  for (const match of text.matchAll(/\[[^\]]+\]\(file:\/\/([^)]+)\)/g)) {
    add(match.index, match[0].length, match[1] ?? '')
  }
  for (const match of text.matchAll(/`([^`\r\n]+(?:\/|\\|\.[a-zA-Z0-9]{1,8}))`/g)) {
    const path = match[1] ?? ''
    if (!/\s{2,}/.test(path)) add(match.index, match[0].length, path)
  }
  return spans.sort((a, b) => a.start - b.start)
}

// Backspace logo após um chip de arquivo, artefato ou grupo apaga o token inteiro, sem deixar sintaxe solta.
export function tokenStartEndingAt(text: string, caret: number): number | null {
  const tokens = [...findFileTokens(text), ...findArtifactTokens(text), ...findGroupTokens(text)]
  return tokens.find((token) => token.end === caret)?.start ?? null
}

export function tokenLabel(text: string): string {
  return text.slice(TOKEN_PREFIX_LENGTH, -1)
}

export function findAttachmentMentions(
  text: string,
  attachments: readonly Pick<Attachment, 'id' | 'name'>[],
): AttachmentMentionSpan[] {
  if (attachments.length === 0 || !text.includes('[')) {
    return []
  }
  const spans: AttachmentMentionSpan[] = []
  for (const attachment of attachments) {
    const marker = `[${attachment.name}]`
    let from = 0
    while (from < text.length) {
      const idx = text.indexOf(marker, from)
      if (idx === -1) break
      spans.push({
        start: idx,
        end: idx + marker.length,
        attachmentId: attachment.id,
        name: attachment.name,
      })
      from = idx + marker.length
    }
  }
  return spans.sort((a, b) => a.start - b.start)
}

type CombinedSpan = { start: number; end: number; segment: (text: string) => HighlightSegment }

export interface HighlightSpans {
  agents?: readonly MentionSpan[]
  tasks?: readonly TaskMentionSpan[]
  attachments?: readonly AttachmentMentionSpan[]
  messages?: readonly MessageRefSpan[]
}

function combinedSpans(text: string, spans: HighlightSpans): CombinedSpan[] {
  const combined: CombinedSpan[] = [
    ...(spans.agents ?? []).map(({ start, end, agent }) => ({
      start,
      end,
      segment: (part: string): HighlightSegment => ({ kind: 'agent', text: part, agent }),
    })),
    ...(spans.tasks ?? []).map(({ start, end, itemId }) => ({
      start,
      end,
      segment: (part: string): HighlightSegment => ({ kind: 'task', text: part, itemId }),
    })),
    ...(spans.attachments ?? []).map(({ start, end, attachmentId, name }) => ({
      start,
      end,
      segment: (part: string): HighlightSegment => ({ kind: 'attachment', text: part, attachmentId, name }),
    })),
    ...(spans.messages ?? []).map(({ start, end, time }) => ({
      start,
      end,
      segment: (part: string): HighlightSegment => ({ kind: 'message', text: part, time }),
    })),
    ...findFileMentions(text).map(({ start, end, path, token }) => ({
      start,
      end,
      segment: (part: string): HighlightSegment => ({ kind: 'file', text: part, path, token }),
    })),
    ...findArtifactTokens(text).map(({ start, end, value }) => ({
      start,
      end,
      segment: (part: string): HighlightSegment => ({ kind: 'artifact', text: part, artifactId: value }),
    })),
    ...findGroupTokens(text).map(({ start, end, value }) => ({
      start,
      end,
      segment: (part: string): HighlightSegment => ({ kind: 'group', text: part, groupId: value }),
    })),
  ]
  return combined.sort((a, b) => a.start - b.start)
}

export function composerHighlightSegments(text: string, spans: HighlightSpans = {}): HighlightSegment[] {
  const segments: HighlightSegment[] = []
  let cursor = 0
  for (const span of combinedSpans(text, spans)) {
    if (span.start < cursor) continue
    if (span.start > cursor) {
      segments.push({ kind: 'text', text: text.slice(cursor, span.start) })
    }
    segments.push(span.segment(text.slice(span.start, span.end)))
    cursor = span.end
  }
  if (cursor < text.length || segments.length === 0) {
    segments.push({ kind: 'text', text: text.slice(cursor) })
  }
  return segments
}
