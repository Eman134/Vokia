// Destaque das menções dentro do HTML já escapado do markdown.
import { findAgentMentions } from './agentMentions'
import { findMessageRefs, formatMessageRef, type MessageLookup, type MessageRefSpan } from './messageRef'
import { CHIP_TONE_CLASSES, MESSAGE_CHIP_CLASSES } from './mentionChips'

const HTML_ESCAPES: Record<string, string> = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&#39;',
}

export const FILE_ICON_SVG =
  '<svg viewBox="0 0 20 20" class="size-3 shrink-0 opacity-85" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M5.5 3.5h6.2l3.8 3.8v9.2a1 1 0 0 1-1 1h-9a1 1 0 0 1-1-1v-12a1 1 0 0 1 1-1Z" /><path d="M11.5 3.5v3.8h4" /></svg>'
const GROUP_ICON_SVG =
  '<svg viewBox="0 0 20 20" class="size-3 shrink-0 opacity-85" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M3 6.5A1.5 1.5 0 0 1 4.5 5h3.4l1.6 1.5h6A1.5 1.5 0 0 1 17 8v6.5a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 3 14.5Z" /></svg>'

const MESSAGE_ICON_SVG =
  '<svg viewBox="0 0 24 24" class="size-3 shrink-0 opacity-85" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 17H7A5 5 0 0 1 7 7h2M15 7h2a5 5 0 1 1 0 10h-2M8 12h8"/></svg>'
const MESSAGE_PREVIEW_CHARS = 160

export function escapeHtml(text: string): string {
  return text.replace(/[&<>"']/g, (char) => HTML_ESCAPES[char])
}

export interface MentionAgent {
  id: string
  name: string
  icon: string
}

export interface MentionTask {
  id: string
  publicId?: string
  title: string
}

export interface MentionArtifact {
  id: string
  title: string
  kind: string
}

export interface MentionArtifactGroup {
  id: string
  name: string
}

export interface InlineMentions {
  agents: readonly MentionAgent[]
  tasks: readonly MentionTask[]
  artifacts: readonly MentionArtifact[]
  artifactGroups: readonly MentionArtifactGroup[]
  findMessage: MessageLookup
}

function highlightMentions(html: string, agents: readonly MentionAgent[]): string {
  let out = ''
  let cursor = 0
  for (const { start, end, agent } of findAgentMentions(html, agents)) {
    const shown = html.slice(start, end).replace(/^@/, '')
    out += `${html.slice(cursor, start)}<span data-mention="${agent.id}" class="${MESSAGE_CHIP_CLASSES} ${CHIP_TONE_CLASSES.agent} cursor-pointer">${agent.icon}${shown}</span>`
    cursor = end
  }
  return out + html.slice(cursor)
}

function highlightTaskMentions(html: string, tasks: readonly MentionTask[]): string {
  if (tasks.length === 0 || !html.includes('#')) return html
  const byKey = new Map<string, MentionTask>()
  for (const task of tasks) {
    byKey.set(task.id.toLowerCase(), task)
    if (task.publicId) byKey.set(task.publicId.toLowerCase(), task)
  }
  return html.replace(/(^|\s)#([\p{L}\p{N}_-]+)(?![\p{L}\p{N}_-])/gu, (full, prefix: string, rawKey: string) => {
    const task = byKey.get(rawKey.toLowerCase())
    if (!task) return full
    const title = escapeHtml(task.title)
    const shownId = escapeHtml(task.publicId ?? rawKey)
    return `${prefix}<span data-task-mention="${escapeHtml(task.id)}" class="${MESSAGE_CHIP_CLASSES} ${CHIP_TONE_CLASSES.task} cursor-pointer hover:underline" title="${title}">#${shownId}</span>`
  })
}

export function renderAttachmentTag(name: string): string {
  const label = escapeHtml(name)
  return `<span data-attachment-mention class="${MESSAGE_CHIP_CLASSES} ${CHIP_TONE_CLASSES.attachment}" title="${label}"><span class="truncate">${label}</span></span>`
}

export function renderArtifactLink(escapedLabel: string, escapedArtifactId: string): string {
  const label = escapedLabel || escapedArtifactId
  return `<button type="button" data-artifact-id="${escapedArtifactId}" class="${MESSAGE_CHIP_CLASSES} ${CHIP_TONE_CLASSES.artifact} cursor-pointer hover:underline" title="${escapedArtifactId}">${FILE_ICON_SVG}<span class="truncate">${label}</span></button>`
}

export function renderArtifactGroupLink(escapedLabel: string, escapedGroupId: string): string {
  const label = escapedLabel || escapedGroupId
  return `<button type="button" data-artifact-group-id="${escapedGroupId}" class="${MESSAGE_CHIP_CLASSES} ${CHIP_TONE_CLASSES.group} cursor-pointer hover:underline" title="${escapedGroupId}">${GROUP_ICON_SVG}<span class="truncate">${label}</span></button>`
}

function highlightArtifactMentions(html: string, artifacts: readonly MentionArtifact[]): string {
  if (artifacts.length === 0) return html
  const byId = new Map<string, MentionArtifact>()
  for (const artifact of artifacts) {
    byId.set(artifact.id.toLowerCase(), artifact)
  }
  return html.replace(/(^|[\s(])(?:artifact:(?:\/\/)?|#)?([\p{L}\p{N}_-]+)(?![\p{L}\p{N}_-])/giu, (full, prefix: string, rawId: string) => {
    const artifact = byId.get(rawId.toLowerCase())
    if (!artifact) return full
    const label = `${escapeHtml(artifact.title)} (${escapeHtml(artifact.id)})`
    return `${prefix}${renderArtifactLink(label, escapeHtml(artifact.id))}`
  })
}

function highlightArtifactGroupMentions(html: string, groups: readonly MentionArtifactGroup[]): string {
  if (groups.length === 0) return html
  const byId = new Map<string, MentionArtifactGroup>()
  for (const group of groups) {
    byId.set(group.id.toLowerCase(), group)
  }
  return html.replace(/(^|[\s(])(?:artifact-group:(?:\/\/)?|#)?([\p{L}\p{N}_-]+)(?![\p{L}\p{N}_-])/giu, (full, prefix: string, rawId: string) => {
    const group = byId.get(rawId.toLowerCase())
    if (!group) return full
    const label = `${escapeHtml(group.name)} (${escapeHtml(group.id)})`
    return `${prefix}${renderArtifactGroupLink(label, escapeHtml(group.id))}`
  })
}

function renderMessageRef({ time, message }: MessageRefSpan): string {
  const chip = `${MESSAGE_CHIP_CLASSES} ${CHIP_TONE_CLASSES.message}`
  const label = `${MESSAGE_ICON_SVG}<span>${formatMessageRef(time)}</span>`
  // Fora do histórico carregado não há para onde ir: o chip só identifica a mensagem.
  if (message === null) return `<span class="${chip}">${label}</span>`
  return `<button type="button" data-message-ref="${time}" class="${chip} cursor-pointer hover:underline" title="${escapeHtml(message.text.slice(0, MESSAGE_PREVIEW_CHARS))}">${label}</button>`
}

// `hold` guarda o chip pronto: o trecho da mensagem no title não pode ganhar outras menções dentro.
export function highlightMessageRefs(text: string, findMessage: MessageLookup, hold: (html: string) => string): string {
  let out = ''
  let cursor = 0
  for (const span of findMessageRefs(text, findMessage)) {
    out += text.slice(cursor, span.start) + hold(renderMessageRef(span))
    cursor = span.end
  }
  return out + text.slice(cursor)
}

export function messageRefFromCode(code: string, findMessage: MessageLookup): string | null {
  const [span] = findMessageRefs(code, findMessage)
  return span && span.start === 0 && span.end === code.length ? renderMessageRef(span) : null
}

export function highlightInlineMentions(html: string, mentions: InlineMentions): string {
  const withAgents = highlightMentions(html, mentions.agents)
  const withTasks = highlightTaskMentions(withAgents, mentions.tasks)
  const withArtifacts = highlightArtifactMentions(withTasks, mentions.artifacts)
  return highlightArtifactGroupMentions(withArtifacts, mentions.artifactGroups)
}
