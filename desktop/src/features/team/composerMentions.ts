import { normalizeName, useRoster } from './useRoster'
import type { Agent } from './events'
import { escapeRegExp } from './agentMentions'
import type { ArtifactTokenSpan } from './artifactToken'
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
  label: string
  path: string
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
  | { kind: 'file'; text: string; label: string; path: string }
  | { kind: 'artifact'; text: string; artifactId: string }

export function findFileMentions(text: string): FileMentionSpan[] {
  const spans: FileMentionSpan[] = []
  const fileLinkRe = /\[([^\]]+)\]\(file:\/\/([^)]+)\)/g
  for (const match of text.matchAll(fileLinkRe)) {
    const start = match.index ?? 0
    const label = match[1] ?? ''
    const path = match[2] ?? ''
    if (!label || !path) continue
    spans.push({ start, end: start + match[0].length, label, path })
  }
  const backtickPathRe = /`([^`\r\n]+(?:\/|\\|\.[a-zA-Z0-9]{1,8}))`/g
  for (const match of text.matchAll(backtickPathRe)) {
    const start = match.index ?? 0
    const end = start + match[0].length
    if (spans.some((s) => start < s.end && end > s.start)) continue
    const path = match[1] ?? ''
    if (!path || /\s{2,}/.test(path)) continue
    const slash = Math.max(path.lastIndexOf('/'), path.lastIndexOf('\\'))
    const label = slash >= 0 ? path.slice(slash + 1) : path
    spans.push({ start, end, label, path })
  }
  return spans.sort((a, b) => a.start - b.start)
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

export function composerHighlightSegments(
  text: string,
  agentSpans: readonly MentionSpan[],
  taskSpans: readonly TaskMentionSpan[],
  attachmentSpans: readonly AttachmentMentionSpan[] = [],
  fileSpans: readonly FileMentionSpan[] = [],
  artifactSpans: readonly ArtifactTokenSpan[] = [],
): HighlightSegment[] {
  type Combined =
    | { kind: 'agent'; start: number; end: number; agent: Agent }
    | { kind: 'task'; start: number; end: number; itemId: string }
    | { kind: 'attachment'; start: number; end: number; attachmentId: string; name: string }
    | { kind: 'file'; start: number; end: number; label: string; path: string }
    | { kind: 'artifact'; start: number; end: number; artifactId: string }

  const combined: Combined[] = [
    ...agentSpans.map((span) => ({ kind: 'agent' as const, start: span.start, end: span.end, agent: span.agent })),
    ...taskSpans.map((span) => ({ kind: 'task' as const, start: span.start, end: span.end, itemId: span.itemId })),
    ...attachmentSpans.map((span) => ({
      kind: 'attachment' as const,
      start: span.start,
      end: span.end,
      attachmentId: span.attachmentId,
      name: span.name,
    })),
    ...fileSpans.map((span) => ({
      kind: 'file' as const,
      start: span.start,
      end: span.end,
      label: span.label,
      path: span.path,
    })),
    ...artifactSpans.map((span) => ({ kind: 'artifact' as const, start: span.start, end: span.end, artifactId: span.artifactId })),
  ].sort((a, b) => a.start - b.start)

  const segments: HighlightSegment[] = []
  let cursor = 0
  for (const span of combined) {
    if (span.start < cursor) continue
    if (span.start > cursor) {
      segments.push({ kind: 'text', text: text.slice(cursor, span.start) })
    }
    if (span.kind === 'agent') {
      segments.push({ kind: 'agent', text: text.slice(span.start, span.end), agent: span.agent })
    } else if (span.kind === 'task') {
      segments.push({ kind: 'task', text: text.slice(span.start, span.end), itemId: span.itemId })
    } else if (span.kind === 'artifact') {
      segments.push({ kind: 'artifact', text: text.slice(span.start, span.end), artifactId: span.artifactId })
    } else if (span.kind === 'file') {
      segments.push({
        kind: 'file',
        text: text.slice(span.start, span.end),
        label: span.label,
        path: span.path,
      })
    } else {
      segments.push({
        kind: 'attachment',
        text: text.slice(span.start, span.end),
        attachmentId: span.attachmentId,
        name: span.name,
      })
    }
    cursor = span.end
  }
  if (cursor < text.length || segments.length === 0) {
    segments.push({ kind: 'text', text: text.slice(cursor) })
  }
  return segments
}
